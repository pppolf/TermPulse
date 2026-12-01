use std::time::Duration;

use russh::ChannelMsg;
use serde::{Deserialize, Serialize};

use crate::error::CoreError;
use crate::ssh::SshSession;

const TMUX_PROBE_TIMEOUT: Duration = Duration::from_secs(3);
const MAX_TMUX_OUTPUT_BYTES: usize = 16 * 1024;

const TMUX_PROBE_CMD: &str = concat!(
    "if command -v tmux >/dev/null 2>&1; then ",
    "printf '__TMUX_OK__\\n'; ",
    "tmux list-sessions -F '#{session_name}\t#{session_windows}\t#{session_attached}\t#{session_created}\t#{session_activity}' 2>/dev/null || true; ",
    "else printf '__TMUX_NONE__\\n'; fi"
);

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TmuxSessionInfo {
    pub name: String,
    pub windows: u32,
    pub attached: bool,
    pub created_at: Option<u64>,
    pub last_activity: Option<u64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TmuxProbeResult {
    pub available: bool,
    pub sessions: Vec<TmuxSessionInfo>,
}

/// Parses output produced by `TMUX_PROBE_CMD` into structured tmux session metadata.
pub fn parse_tmux_probe_output(raw: &str) -> TmuxProbeResult {
    let mut available = false;
    let mut sessions = Vec::new();

    for line in raw.lines() {
        let trimmed = line.trim_end_matches('\r');
        if trimmed == "__TMUX_OK__" {
            available = true;
            continue;
        }
        if trimmed == "__TMUX_NONE__" {
            return TmuxProbeResult {
                available: false,
                sessions: Vec::new(),
            };
        }
        if !available || trimmed.is_empty() {
            continue;
        }
        let cols: Vec<&str> = trimmed.split('\t').collect();
        if cols.len() < 3 {
            continue;
        }
        let name = cols[0].trim();
        if name.is_empty() || name.chars().any(|c| c.is_control()) {
            continue;
        }
        let windows = cols[1].trim().parse::<u32>().unwrap_or(1).max(1);
        let attached = cols[2].trim().parse::<u32>().unwrap_or(0) > 0;
        let created_at = cols
            .get(3)
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|&v| v > 0);
        let last_activity = cols
            .get(4)
            .and_then(|v| v.trim().parse::<u64>().ok())
            .filter(|&v| v > 0);

        sessions.push(TmuxSessionInfo {
            name: name.to_string(),
            windows,
            attached,
            created_at,
            last_activity,
        });
    }

    // Surface detached sessions first, then most recently active
    sessions.sort_by(|a, b| {
        a.attached
            .cmp(&b.attached)
            .then_with(|| b.last_activity.cmp(&a.last_activity))
            .then_with(|| a.name.cmp(&b.name))
    });

    TmuxProbeResult {
        available,
        sessions,
    }
}

/// Probes remote `tmux` availability and active sessions over an isolated SSH `exec`
/// channel (zero interference with the interactive PTY).
pub async fn probe_tmux_sessions(session: &SshSession) -> Result<TmuxProbeResult, CoreError> {
    let mut channel = tokio::time::timeout(TMUX_PROBE_TIMEOUT, session.open_exec_channel())
        .await
        .map_err(|_| CoreError::Timeout("opening tmux probe exec channel timed out".into()))??;

    tokio::time::timeout(TMUX_PROBE_TIMEOUT, channel.exec(true, TMUX_PROBE_CMD))
        .await
        .map_err(|_| CoreError::Timeout("tmux probe exec request timed out".into()))?
        .map_err(|e| CoreError::ChannelFailed(format!("tmux probe exec failed: {e}")))?;

    let mut out = Vec::with_capacity(1024);
    let _ = tokio::time::timeout(TMUX_PROBE_TIMEOUT, async {
        while let Some(msg) = channel.wait().await {
            match msg {
                ChannelMsg::Data { data } => {
                    let remaining = MAX_TMUX_OUTPUT_BYTES.saturating_sub(out.len());
                    if remaining > 0 {
                        let take = remaining.min(data.len());
                        out.extend_from_slice(&data[..take]);
                    }
                }
                ChannelMsg::Eof | ChannelMsg::Close => break,
                _ => {}
            }
        }
    })
    .await;

    let _ = channel.close().await;
    let text = String::from_utf8_lossy(&out);
    Ok(parse_tmux_probe_output(&text))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_active_tmux_sessions_and_sorts_detached_first() {
        let raw = "\
__TMUX_OK__\n\
prod-logs\t2\t1\t1700000100\t1700000500\n\
ml train\t4\t0\t1700000000\t1700000900\n\
api\t1\t0\t1700000050\t1700000400\n";

        let res = parse_tmux_probe_output(raw);
        assert!(res.available);
        assert_eq!(res.sessions.len(), 3);
        assert_eq!(res.sessions[0].name, "ml train");
        assert!(!res.sessions[0].attached);
        assert_eq!(res.sessions[0].windows, 4);
        assert_eq!(res.sessions[1].name, "api");
        assert!(!res.sessions[1].attached);
        assert_eq!(res.sessions[2].name, "prod-logs");
        assert!(res.sessions[2].attached);
    }

    #[test]
    fn handles_tmux_installed_without_sessions_and_missing_tmux() {
        let empty = parse_tmux_probe_output("__TMUX_OK__\n");
        assert!(empty.available);
        assert!(empty.sessions.is_empty());

        let missing = parse_tmux_probe_output("__TMUX_NONE__\n");
        assert!(!missing.available);
        assert!(missing.sessions.is_empty());
    }

    #[test]
    fn rejects_control_characters_in_session_names() {
        let malicious = "__TMUX_OK__\nbad\x1bname\t1\t0\nvalid_1\t2\t0\n";
        let res = parse_tmux_probe_output(malicious);
        assert_eq!(res.sessions.len(), 1);
        assert_eq!(res.sessions[0].name, "valid_1");
    }
}
