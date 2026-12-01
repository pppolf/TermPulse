use std::collections::HashMap;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

use crate::db::{now_unix_secs, Database, HistoryEntry, Snippet};
use crate::error::CoreError;

const SENSITIVE_SUBSTRINGS: &[&str] = &[
    "password=",
    "passwd=",
    "passwd ",
    "secret=",
    "token=",
    "api_key=",
    "apikey=",
    "access_key=",
    "authorization:",
    "bearer ",
    "sshpass",
    "-----begin ",
    "private key-----",
];

/// Returns true if a command must NEVER be recorded in command history (AC-09):
/// - empty or leading-space commands (`HISTCONTROL=ignorespace` convention)
/// - multiline or control-character payloads
/// - commands containing password / token / private-key patterns
pub fn is_sensitive_or_ignored_command(command: &str) -> bool {
    if command.is_empty() || command.starts_with(' ') || command.starts_with('\t') {
        return true;
    }
    if command.contains('\n')
        || command.contains('\r')
        || command
            .bytes()
            .any(|b| b < 0x20 && b != b'\t' || b == 0x7f)
    {
        return true;
    }

    let lower = command.to_ascii_lowercase();
    if SENSITIVE_SUBSTRINGS.iter().any(|pat| lower.contains(pat)) {
        return true;
    }

    // Detect `mysql -pSecret` or `mysql -u root -p...` inline password flags
    if lower.contains("mysql ") && (lower.contains(" -p") && !lower.ends_with(" -p")) {
        for tok in lower.split_whitespace() {
            if tok.starts_with("-p") && tok.len() > 2 && !tok.starts_with("--port") {
                return true;
            }
        }
    }

    // Detect `export ..._KEY=...` or `export ..._SECRET=...` or `export ..._PASS=...`
    if lower.contains("export ") {
        for tok in lower.split_whitespace() {
            if let Some((var, _val)) = tok.split_once('=') {
                if var.contains("pass")
                    || var.contains("secret")
                    || var.contains("token")
                    || var.ends_with("_key")
                {
                    return true;
                }
            }
        }
    }

    false
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryCandidate {
    pub id: String,
    pub command: String,
    pub title: Option<String>,
    pub source: String, // "history" | "snippet"
    pub same_host: bool,
    pub use_count: i64,
    pub score: f64,
}

#[derive(Debug, Default)]
struct IndexState {
    history: Vec<HistoryEntry>,
    snippets: Vec<Snippet>,
    host_groups: HashMap<String, Option<String>>,
}

/// Fast in-memory frecency index backed by SQLite, designed to serve 10,000+ history
/// entries with P95 well under 100ms (AC-08).
pub struct HistoryIndex {
    state: RwLock<IndexState>,
}

impl Default for HistoryIndex {
    fn default() -> Self {
        Self::new()
    }
}

impl HistoryIndex {
    pub fn new() -> Self {
        Self {
            state: RwLock::new(IndexState::default()),
        }
    }

    pub fn reload_from_db(&self, db: &Database) -> Result<(), CoreError> {
        let history = db.list_all_history()?;
        let snippets = db.list_snippets()?;
        let hosts = db.list_hosts()?;
        let host_groups = hosts.into_iter().map(|h| (h.id, h.group_id)).collect();

        let mut guard = self
            .state
            .write()
            .map_err(|_| CoreError::Database("history index lock poisoned".into()))?;
        guard.history = history;
        guard.snippets = snippets;
        guard.host_groups = host_groups;
        Ok(())
    }

    pub fn upsert_history_in_memory(&self, entry: HistoryEntry) {
        if let Ok(mut guard) = self.state.write() {
            if let Some(existing) = guard.history.iter_mut().find(|e| e.id == entry.id) {
                *existing = entry;
            } else {
                guard.history.push(entry);
            }
        }
    }

    pub fn remove_history_in_memory(&self, id: &str) {
        if let Ok(mut guard) = self.state.write() {
            guard.history.retain(|e| e.id != id);
        }
    }

    pub fn clear_history_in_memory(&self, host_id: Option<&str>) {
        if let Ok(mut guard) = self.state.write() {
            match host_id {
                Some(hid) => guard.history.retain(|e| e.host_id != hid),
                None => guard.history.clear(),
            }
        }
    }

    pub fn query(
        &self,
        query: &str,
        host_id: Option<&str>,
        username: Option<&str>,
        limit: usize,
    ) -> Vec<HistoryCandidate> {
        let q = query.trim().to_ascii_lowercase();
        let max_results = limit.clamp(1, 50);
        let now = now_unix_secs();

        let Ok(guard) = self.state.read() else {
            return Vec::new();
        };

        let active_group = host_id.and_then(|hid| guard.host_groups.get(hid).cloned()).flatten();

        let mut scored: Vec<HistoryCandidate> = Vec::with_capacity(max_results * 2);

        // 1. Score snippets (always available even on cold-start)
        for snip in &guard.snippets {
            let scope_match = match snip.scope_type.as_str() {
                "global" => true,
                "host" => host_id.is_some() && snip.scope_id.as_deref() == host_id,
                "group" => active_group.is_some() && snip.scope_id == active_group,
                _ => false,
            };
            if !scope_match {
                continue;
            }

            let match_score = if q.is_empty() {
                1.0
            } else {
                let cmd_lower = snip.command.to_ascii_lowercase();
                let title_lower = snip.title.to_ascii_lowercase();
                score_text_match(&q, &cmd_lower).max(score_text_match(&q, &title_lower) * 0.9)
            };
            if match_score <= 0.0 {
                continue;
            }

            let freq = (1.0 + snip.use_count.max(0) as f64).ln_1p();
            scored.push(HistoryCandidate {
                id: snip.id.clone(),
                command: snip.command.clone(),
                title: Some(snip.title.clone()),
                source: "snippet".to_string(),
                same_host: snip.scope_type == "host",
                use_count: snip.use_count,
                score: match_score * 2.0 * (1.0 + freq * 0.4),
            });
        }

        // 2. Score command history
        for item in &guard.history {
            let match_score = if q.is_empty() {
                1.0
            } else {
                let cmd_lower = item.command.to_ascii_lowercase();
                score_text_match(&q, &cmd_lower)
            };
            if match_score <= 0.0 {
                continue;
            }

            let same_host = host_id.is_some_and(|hid| hid == item.host_id);
            let same_user = username.is_some_and(|u| u == item.username);
            let same_group = !same_host
                && active_group.is_some()
                && guard
                    .host_groups
                    .get(&item.host_id)
                    .and_then(|g| g.as_ref())
                    == active_group.as_ref();

            let scope_weight = if same_host && same_user {
                3.0
            } else if same_host {
                2.2
            } else if same_group {
                1.5
            } else {
                0.85
            };

            let age_hours = ((now - item.last_used_at).max(0) as f64) / 3600.0;
            let recency = 1.0 / (1.0 + age_hours / 48.0);
            let freq = (1.0 + item.use_count.max(1) as f64).ln();

            scored.push(HistoryCandidate {
                id: item.id.clone(),
                command: item.command.clone(),
                title: None,
                source: "history".to_string(),
                same_host,
                use_count: item.use_count,
                score: match_score * scope_weight * (1.0 + freq * 0.5 + recency),
            });
        }

        scored.sort_by(|a, b| {
            b.score
                .partial_cmp(&a.score)
                .unwrap_or(std::cmp::Ordering::Equal)
        });

        // Deduplicate by exact command string keeping highest-scored occurrence
        let mut deduped: Vec<HistoryCandidate> = Vec::with_capacity(max_results);
        for item in scored {
            if !deduped.iter().any(|existing| existing.command == item.command) {
                deduped.push(item);
                if deduped.len() >= max_results {
                    break;
                }
            }
        }
        deduped
    }
}

fn score_text_match(query_lower: &str, target_lower: &str) -> f64 {
    if target_lower.starts_with(query_lower) {
        return 10.0;
    }
    if target_lower.contains(query_lower) {
        // Bonus if match starts on a word boundary
        if let Some(idx) = target_lower.find(query_lower) {
            let prev = target_lower.as_bytes().get(idx.saturating_sub(1)).copied();
            if matches!(prev, Some(b' ' | b'/' | b'-' | b'_' | b'|')) {
                return 6.5;
            }
        }
        return 4.0;
    }

    // Multi-term all-tokens substring match (e.g. "docker log" matches "docker compose logs -f")
    let parts: Vec<&str> = query_lower.split_whitespace().collect();
    if parts.len() > 1 && parts.iter().all(|p| target_lower.contains(p)) {
        return 5.0;
    }

    0.0
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::HostConfig;
    use std::time::Instant;

    #[test]
    fn sensitive_commands_are_filtered_out() {
        assert!(is_sensitive_or_ignored_command(" ls -la"));
        assert!(is_sensitive_or_ignored_command("curl -H 'Authorization: Bearer xyz' https://a"));
        assert!(is_sensitive_or_ignored_command("export API_SECRET=12345"));
        assert!(is_sensitive_or_ignored_command("mysql -u root -pmypassword db"));
        assert!(is_sensitive_or_ignored_command("sshpass -p 123 ssh host"));
        assert!(is_sensitive_or_ignored_command("echo a\necho b"));

        assert!(!is_sensitive_or_ignored_command("git status --short"));
        assert!(!is_sensitive_or_ignored_command("docker logs -f api"));
        assert!(!is_sensitive_or_ignored_command("systemctl restart nginx"));
    }

    #[test]
    fn ten_thousand_history_entries_meet_ac08_p95_under_100ms() {
        let db = Database::open_in_memory().unwrap();
        db.upsert_host(HostConfig {
            id: "h-perf".into(),
            group_id: None,
            name: "perf-01".into(),
            hostname: "10.0.0.1".into(),
            port: 22,
            username: "dev".into(),
            credential_id: None,
            jump_host_id: None,
            proxy_json: None,
            keepalive_sec: 30,
            history_enabled: true,
            tags: vec![],
            notes: String::new(),
            startup_command: String::new(),
            env_color: String::new(),
            auto_reconnect: false,
            created_at: 0,
            updated_at: 0,
        })
        .unwrap();

        let index = HistoryIndex::new();
        {
            let mut guard = index.state.write().unwrap();
            let now = now_unix_secs();
            for i in 0..10_000usize {
                let cmd = match i % 5 {
                    0 => format!("git status --short #rev-{i}"),
                    1 => format!("docker logs --tail 200 service-{i}"),
                    2 => format!("systemctl restart worker-{i}.service"),
                    3 => format!("kubectl get pods -n ns-{i}"),
                    _ => format!("tail -f /var/log/app/node-{i}.log"),
                };
                guard.history.push(HistoryEntry {
                    id: format!("id-{i}"),
                    host_id: "h-perf".into(),
                    username: "dev".into(),
                    command_head: cmd.split_whitespace().next().unwrap_or("").into(),
                    command: cmd,
                    use_count: (i % 17 + 1) as i64,
                    last_used_at: now - (i as i64 * 10),
                });
            }
        }

        let queries = [
            "git sta",
            "docker logs",
            "systemctl res",
            "kubectl get",
            "tail -f /var",
        ];
        let mut durations_ms = Vec::with_capacity(100);
        for run in 0..100 {
            let q = queries[run % queries.len()];
            let t0 = Instant::now();
            let hits = index.query(q, Some("h-perf"), Some("dev"), 10);
            let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
            assert!(!hits.is_empty(), "query `{q}` must return matches");
            durations_ms.push(elapsed_ms);
        }

        durations_ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let under_100 = durations_ms.iter().filter(|&&d| d < 100.0).count();
        let p95 = durations_ms[94];
        assert!(
            under_100 >= 95,
            "AC-08 failed: only {under_100}/100 under 100ms (p95={p95:.2}ms)"
        );
    }
}
