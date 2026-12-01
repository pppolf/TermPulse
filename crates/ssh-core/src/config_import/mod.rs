use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedSshHost {
    pub alias: String,
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub identity_file: Option<String>,
}

/// Parses an OpenSSH client config (`~/.ssh/config`) into concrete importable host entries.
/// Wildcard blocks (`Host *`, `Host *.prod`) are applied as fallback defaults only and are
/// never emitted as standalone connectable hosts.
pub fn parse_ssh_config(content: &str) -> Vec<ImportedSshHost> {
    #[derive(Default, Clone)]
    struct Block {
        patterns: Vec<String>,
        hostname: Option<String>,
        port: Option<u16>,
        user: Option<String>,
        identity_file: Option<String>,
    }

    let mut blocks: Vec<Block> = Vec::new();
    let mut current: Option<Block> = None;

    for raw_line in content.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }

        // OpenSSH supports `Key Value` or `Key=Value`
        let (key, val) = if let Some((k, v)) = line.split_once('=') {
            (k.trim(), v.trim())
        } else if let Some(pos) = line.find(char::is_whitespace) {
            (line[..pos].trim(), line[pos..].trim())
        } else {
            continue;
        };

        let key_lower = key.to_ascii_lowercase();
        let val = val.trim_matches('"').trim();

        if key_lower == "host" {
            if let Some(prev) = current.take() {
                blocks.push(prev);
            }
            let patterns = val
                .split_whitespace()
                .map(|s| s.to_string())
                .collect::<Vec<_>>();
            current = Some(Block {
                patterns,
                ..Default::default()
            });
            continue;
        }

        let Some(block) = current.as_mut() else {
            continue;
        };

        match key_lower.as_str() {
            "hostname" if block.hostname.is_none() => {
                block.hostname = Some(val.to_string());
            }
            "port" if block.port.is_none() => {
                if let Ok(p) = val.parse::<u16>() {
                    if p > 0 {
                        block.port = Some(p);
                    }
                }
            }
            "user" if block.user.is_none() => {
                block.user = Some(val.to_string());
            }
            "identityfile" if block.identity_file.is_none() => {
                block.identity_file = Some(val.to_string());
            }
            _ => {}
        }
    }

    if let Some(last) = current {
        blocks.push(last);
    }

    // Collect global wildcard defaults (`Host *`)
    let mut default_user: Option<String> = None;
    let mut default_port: Option<u16> = None;
    let mut default_identity: Option<String> = None;

    for b in &blocks {
        if b.patterns.iter().any(|p| p == "*") {
            if default_user.is_none() {
                default_user = b.user.clone();
            }
            if default_port.is_none() {
                default_port = b.port;
            }
            if default_identity.is_none() {
                default_identity = b.identity_file.clone();
            }
        }
    }

    let mut results = Vec::new();
    for b in blocks {
        for pat in b.patterns {
            if pat.contains('*') || pat.contains('?') || pat.starts_with('!') {
                continue;
            }
            let hostname = b.hostname.clone().unwrap_or_else(|| pat.clone());
            let port = b.port.or(default_port).unwrap_or(22);
            let username = b
                .user
                .clone()
                .or_else(|| default_user.clone())
                .unwrap_or_else(|| "root".to_string());
            let identity_file = b.identity_file.clone().or_else(|| default_identity.clone());

            results.push(ImportedSshHost {
                alias: pat,
                hostname,
                port,
                username,
                identity_file,
            });
        }
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_concrete_hosts_and_applies_wildcard_defaults() {
        let sample = r#"
# Dev servers
Host dev-01
  HostName 10.0.1.10
  Port 2222
  User deploy
  IdentityFile ~/.ssh/id_ed25519

Host logs-02 db-03
  HostName=10.0.1.20

Host *
  User ubuntu
  Port 2200
  IdentityFile ~/.ssh/default_key
"#;

        let hosts = parse_ssh_config(sample);
        assert_eq!(hosts.len(), 3);
        assert_eq!(hosts[0].alias, "dev-01");
        assert_eq!(hosts[0].hostname, "10.0.1.10");
        assert_eq!(hosts[0].port, 2222);
        assert_eq!(hosts[0].username, "deploy");
        assert_eq!(hosts[0].identity_file.as_deref(), Some("~/.ssh/id_ed25519"));

        assert_eq!(hosts[1].alias, "logs-02");
        assert_eq!(hosts[1].hostname, "10.0.1.20");
        assert_eq!(hosts[1].port, 2200);
        assert_eq!(hosts[1].username, "ubuntu");
        assert_eq!(hosts[1].identity_file.as_deref(), Some("~/.ssh/default_key"));

        assert_eq!(hosts[2].alias, "db-03");
    }
}
