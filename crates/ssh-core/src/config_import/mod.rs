use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::CoreError;

const MAX_INCLUDE_DEPTH: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedSshHost {
    pub alias: String,
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub identity_file: Option<String>,
    #[serde(default)]
    pub proxy_jump: Option<String>,
}

fn expand_include_pattern(pattern: &str, base_dir: &Path) -> Vec<PathBuf> {
    let trimmed = pattern.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Vec::new();
    }

    let resolved = if let Some(rest) = trimmed.strip_prefix("~/").or_else(|| trimmed.strip_prefix("~\\")) {
        let home = std::env::var_os("USERPROFILE")
            .or_else(|| std::env::var_os("HOME"))
            .map(PathBuf::from);
        match home {
            Some(h) => h.join(rest),
            None => base_dir.join(trimmed),
        }
    } else {
        let p = PathBuf::from(trimmed);
        if p.is_absolute() {
            p
        } else {
            base_dir.join(p)
        }
    };

    let Some(file_name) = resolved.file_name().and_then(|n| n.to_str()) else {
        return Vec::new();
    };

    if !file_name.contains('*') && !file_name.contains('?') {
        return if resolved.is_file() {
            vec![resolved]
        } else {
            Vec::new()
        };
    }

    let Some(parent) = resolved.parent() else {
        return Vec::new();
    };
    let Ok(entries) = std::fs::read_dir(parent) else {
        return Vec::new();
    };

    let mut matched: Vec<PathBuf> = entries
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .filter(|p| p.is_file())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|name| wildcard_match(file_name, name))
        })
        .collect();
    matched.sort();
    matched
}

fn wildcard_match(pattern: &str, text: &str) -> bool {
    let p: Vec<char> = pattern.chars().collect();
    let t: Vec<char> = text.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let (mut star_idx, mut match_idx) = (None, 0usize);

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }

    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

fn flatten_includes(
    path: &Path,
    depth: usize,
    visited: &mut HashSet<PathBuf>,
    out: &mut String,
) -> Result<(), CoreError> {
    if depth > MAX_INCLUDE_DEPTH {
        return Ok(());
    }
    let canonical = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if !visited.insert(canonical) {
        return Ok(());
    }

    let content = std::fs::read_to_string(path)
        .map_err(|e| CoreError::ConfigImport(format!("failed to read {}: {e}", path.display())))?;
    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));

    for raw_line in content.lines() {
        let stripped = raw_line.split('#').next().unwrap_or("").trim();
        let maybe_include = if let Some((k, v)) = stripped.split_once('=') {
            if k.trim().eq_ignore_ascii_case("include") {
                Some(v.trim())
            } else {
                None
            }
        } else if let Some(pos) = stripped.find(char::is_whitespace) {
            if stripped[..pos].trim().eq_ignore_ascii_case("include") {
                Some(stripped[pos..].trim())
            } else {
                None
            }
        } else {
            None
        };

        if let Some(patterns_str) = maybe_include {
            for pat in patterns_str.split_whitespace() {
                for included_path in expand_include_pattern(pat, base_dir) {
                    let _ = flatten_includes(&included_path, depth + 1, visited, out);
                }
            }
        } else {
            out.push_str(raw_line);
            out.push('\n');
        }
    }

    Ok(())
}

/// Reads an OpenSSH client config file (e.g. `~/.ssh/config`), recursively expanding `Include`
/// directives with cycle protection, and parses concrete importable host entries.
pub fn parse_ssh_config_file(path: &Path) -> Result<Vec<ImportedSshHost>, CoreError> {
    let mut visited = HashSet::new();
    let mut flattened = String::new();
    flatten_includes(path, 0, &mut visited, &mut flattened)?;
    Ok(parse_ssh_config(&flattened))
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
        proxy_jump: Option<String>,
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
            "proxyjump"
                if block.proxy_jump.is_none()
                    && !val.is_empty()
                    && !val.eq_ignore_ascii_case("none") =>
            {
                block.proxy_jump = Some(val.to_string());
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
    let mut default_proxy_jump: Option<String> = None;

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
            if default_proxy_jump.is_none() {
                default_proxy_jump = b.proxy_jump.clone();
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
            let proxy_jump = b
                .proxy_jump
                .clone()
                .or_else(|| default_proxy_jump.clone())
                .filter(|pj| !pj.eq_ignore_ascii_case(&pat));

            results.push(ImportedSshHost {
                alias: pat,
                hostname,
                port,
                username,
                identity_file,
                proxy_jump,
            });
        }
    }

    results
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_concrete_hosts_proxyjump_and_wildcard_defaults() {
        let sample = r#"
# Dev servers
Host bastion
  HostName 10.0.0.1
  User ops

Host dev-01
  HostName 10.0.1.10
  Port 2222
  User deploy
  IdentityFile ~/.ssh/id_ed25519
  ProxyJump bastion

Host logs-02 db-03
  HostName=10.0.1.20
  ProxyJump none

Host *
  User ubuntu
  Port 2200
  IdentityFile ~/.ssh/default_key
"#;

        let hosts = parse_ssh_config(sample);
        assert_eq!(hosts.len(), 4);
        assert_eq!(hosts[0].alias, "bastion");
        assert_eq!(hosts[0].proxy_jump, None);

        assert_eq!(hosts[1].alias, "dev-01");
        assert_eq!(hosts[1].hostname, "10.0.1.10");
        assert_eq!(hosts[1].port, 2222);
        assert_eq!(hosts[1].username, "deploy");
        assert_eq!(hosts[1].identity_file.as_deref(), Some("~/.ssh/id_ed25519"));
        assert_eq!(hosts[1].proxy_jump.as_deref(), Some("bastion"));

        assert_eq!(hosts[2].alias, "logs-02");
        assert_eq!(hosts[2].hostname, "10.0.1.20");
        assert_eq!(hosts[2].port, 2200);
        assert_eq!(hosts[2].username, "ubuntu");
        assert_eq!(hosts[2].identity_file.as_deref(), Some("~/.ssh/default_key"));
        assert_eq!(hosts[2].proxy_jump, None);

        assert_eq!(hosts[3].alias, "db-03");
    }

    #[test]
    fn expands_include_globs_and_prevents_cycles() {
        let dir = std::env::temp_dir().join(format!("termpulse-sshcfg-{}", uuid::Uuid::new_v4()));
        let conf_d = dir.join("config.d");
        std::fs::create_dir_all(&conf_d).unwrap();

        let main_cfg = dir.join("config");
        let sub_a = conf_d.join("10-prod.conf");
        let sub_b = conf_d.join("20-cycle.conf");

        std::fs::write(
            &main_cfg,
            "Include config.d/*.conf\n\nHost main-box\n  HostName 10.0.0.2\n  User root\n",
        )
        .unwrap();
        std::fs::write(
            &sub_a,
            "Host prod-app\n  HostName 10.20.0.5\n  User deploy\n  ProxyJump main-box\n",
        )
        .unwrap();
        // Deliberate self/parent cycle must not infinite-loop
        std::fs::write(
            &sub_b,
            format!("Include {}\nHost staging\n  HostName 10.30.0.9\n", main_cfg.display()),
        )
        .unwrap();

        let hosts = parse_ssh_config_file(&main_cfg).unwrap();
        let aliases: Vec<&str> = hosts.iter().map(|h| h.alias.as_str()).collect();
        assert_eq!(aliases, vec!["prod-app", "staging", "main-box"]);
        assert_eq!(hosts[0].proxy_jump.as_deref(), Some("main-box"));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
