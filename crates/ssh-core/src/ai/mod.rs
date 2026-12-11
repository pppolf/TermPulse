use std::net::IpAddr;

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::error::CoreError;

pub const AI_API_KEY_SECRET_REF: &str = "ai:api_key";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiRiskLevel {
    Safe,
    Caution,
    Destructive,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiDraftRequest {
    pub prompt: String,
    pub os_hint: Option<String>,
    pub cwd: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AiDraftResponse {
    pub command: String,
    pub explanation: String,
    pub risk: AiRiskLevel,
    pub model: String,
}

fn extract_http_authority_host(after_scheme: &str) -> Result<String, CoreError> {
    let authority = after_scheme
        .split(['/', '?', '#'])
        .next()
        .unwrap_or("")
        .trim();
    if authority.is_empty() {
        return Err(CoreError::InvalidArgument(
            "AI API Base URL is missing a hostname".into(),
        ));
    }
    if authority.contains('@') {
        return Err(CoreError::InvalidArgument(
            "AI API Base URL must not embed credentials in the URL".into(),
        ));
    }
    if let Some(rest) = authority.strip_prefix('[') {
        let Some(end) = rest.find(']') else {
            return Err(CoreError::InvalidArgument(
                "AI API Base URL has an invalid IPv6 host".into(),
            ));
        };
        let host = &rest[..end];
        if host.is_empty() {
            return Err(CoreError::InvalidArgument(
                "AI API Base URL has an empty IPv6 host".into(),
            ));
        }
        return Ok(host.to_string());
    }
    let host = match authority.rsplit_once(':') {
        Some((h, port)) if !h.is_empty() && port.chars().all(|c| c.is_ascii_digit()) => h,
        _ => authority,
    };
    if host.is_empty() {
        return Err(CoreError::InvalidArgument(
            "AI API Base URL is missing a hostname".into(),
        ));
    }
    Ok(host.to_string())
}

fn is_local_or_private_host(host: &str) -> bool {
    let lower = host.trim_end_matches('.').to_ascii_lowercase();
    if lower == "localhost"
        || lower.ends_with(".localhost")
        || lower.ends_with(".local")
        || lower.ends_with(".lan")
        || lower.ends_with(".internal")
        || lower.ends_with(".home.arpa")
    {
        return true;
    }
    if let Ok(ip) = lower.parse::<IpAddr>() {
        return match ip {
            IpAddr::V4(v4) => {
                let [a, b, _, _] = v4.octets();
                v4.is_loopback()
                    || v4.is_private()
                    || v4.is_link_local()
                    // RFC 6598 Shared Address Space (commonly used by Tailscale/WireGuard meshes)
                    || (a == 100 && (64..=127).contains(&b))
            }
            IpAddr::V6(v6) => {
                let first = v6.segments()[0];
                v6.is_loopback()
                    || (first & 0xfe00) == 0xfc00 // fc00::/7 Unique Local
                    || (first & 0xffc0) == 0xfe80 // fe80::/10 Link-Local
            }
        };
    }
    // Single-label intranet hostnames without dots (e.g. `http://ollama:11434/v1`)
    !lower.contains('.') && !lower.contains(':')
}

/// Validates and normalizes an OpenAI-compatible base URL into a `/chat/completions` endpoint.
/// Enforces `https://` for public internet hosts while permitting `http://` for loopback and
/// private LAN/intranet deployments (e.g. local Ollama, vLLM, LM Studio).
pub fn normalize_chat_completions_url(base_url: &str) -> Result<String, CoreError> {
    let trimmed = base_url.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        return Err(CoreError::InvalidArgument(
            "AI API Base URL cannot be empty".into(),
        ));
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(CoreError::InvalidArgument(
            "AI API Base URL contains invalid whitespace or control characters".into(),
        ));
    }
    if let Some(after_https) = trimmed.strip_prefix("https://") {
        let _ = extract_http_authority_host(after_https)?;
    } else if let Some(after_http) = trimmed.strip_prefix("http://") {
        let host = extract_http_authority_host(after_http)?;
        if !is_local_or_private_host(&host) {
            return Err(CoreError::InvalidArgument(
                "Public AI API endpoints must use https:// to protect your API key and prompts (http:// is allowed only for localhost or private LAN hosts)".into(),
            ));
        }
    } else {
        return Err(CoreError::InvalidArgument(
            "AI API Base URL must start with https:// or http://".into(),
        ));
    }
    if trimmed.ends_with("/chat/completions") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{trimmed}/chat/completions"))
    }
}

/// Builds an OpenAI-compatible chat completion JSON request body.
/// Strictly transmits only the user's prompt plus non-sensitive OS/CWD hints
/// (never terminal output, history, or credentials).
pub fn build_chat_completion_payload(model: &str, req: &AiDraftRequest) -> serde_json::Value {
    let os_ctx = req
        .os_hint
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Linux");
    let cwd_ctx = req
        .cwd
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("~");

    let system_prompt = concat!(
        "You are a senior Linux/Unix SRE assistant inside an SSH terminal client. ",
        "Convert the user's request into a single-line POSIX shell command draft for review. ",
        "Respond ONLY with a compact JSON object with keys: ",
        "{\"command\": \"<single-line command>\", \"explanation\": \"<brief explanation within 60 chars in the same language as the user's task>\", \"risk\": \"safe|caution|destructive\"}. ",
        "Never include markdown fences, newlines inside command, or placeholders unless unavoidable."
    );
    let user_msg = format!(
        "Target OS: {os_ctx}\nCurrent directory: {cwd_ctx}\nTask: {}",
        req.prompt.trim()
    );

    json!({
        "model": model.trim(),
        "temperature": 0.1,
        "max_tokens": 320,
        "messages": [
            { "role": "system", "content": system_prompt },
            { "role": "user", "content": user_msg }
        ]
    })
}

/// Deterministic static risk classifier ensuring dangerous shell patterns are always flagged
/// regardless of how the upstream LLM labeled them.
pub fn classify_command_risk(command: &str) -> AiRiskLevel {
    let lower = command.to_ascii_lowercase();
    const DESTRUCTIVE_PATTERNS: &[&str] = &[
        "rm -rf",
        "rm -fr",
        "mkfs",
        "dd if=",
        "shred ",
        "wipefs",
        "fdisk ",
        "parted ",
        "shutdown",
        "reboot",
        "poweroff",
        "init 0",
        "init 6",
        "iptables -f",
        "chmod -r 777 /",
        "chown -r",
        "drop database",
        "drop table",
        "truncate table",
        ":(){:|:&};:",
    ];
    if DESTRUCTIVE_PATTERNS.iter().any(|pat| lower.contains(pat))
        || (lower.contains("rm ") && (lower.contains(" /") || lower.contains("/*")))
        || (lower.contains("curl ") && lower.contains("| sh"))
        || (lower.contains("curl ") && lower.contains("| bash"))
        || (lower.contains("wget ") && lower.contains("| sh"))
    {
        return AiRiskLevel::Destructive;
    }

    const CAUTION_PATTERNS: &[&str] = &[
        "sudo ",
        "rm ",
        "kill ",
        "pkill ",
        "killall ",
        "systemctl stop",
        "systemctl restart",
        "systemctl disable",
        "docker rm",
        "docker stop",
        "docker system prune",
        "kubectl delete",
        "chmod ",
        "chown ",
        "mv ",
        "sed -i",
        "ufw ",
        "iptables ",
    ];
    if CAUTION_PATTERNS.iter().any(|pat| lower.contains(pat)) {
        return AiRiskLevel::Caution;
    }

    AiRiskLevel::Safe
}

fn risk_rank(level: AiRiskLevel) -> u8 {
    match level {
        AiRiskLevel::Safe => 0,
        AiRiskLevel::Caution => 1,
        AiRiskLevel::Destructive => 2,
    }
}

fn strip_code_fences(raw: &str) -> &str {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        let after_lang = rest
            .find('\n')
            .map(|idx| &rest[idx + 1..])
            .unwrap_or(rest);
        return after_lang
            .trim_end()
            .strip_suffix("```")
            .unwrap_or(after_lang)
            .trim();
    }
    trimmed
}

fn sanitize_single_line_command(raw: &str) -> String {
    let unwrapped = strip_code_fences(raw).trim();
    let trimmed_prompt = unwrapped
        .strip_prefix("$ ")
        .or_else(|| unwrapped.strip_prefix("# "))
        .unwrap_or(unwrapped);
    trimmed_prompt
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" && ")
        .chars()
        .filter(|c| !c.is_control() || *c == '\t')
        .collect::<String>()
        .trim()
        .to_string()
}

/// Parses an OpenAI-compatible JSON completion body into a sanitized single-line command draft.
pub fn parse_chat_completion_response(
    raw_body: &str,
    model: &str,
) -> Result<AiDraftResponse, CoreError> {
    let root: serde_json::Value = serde_json::from_str(raw_body)
        .map_err(|e| CoreError::InvalidArgument(format!("AI response is not valid JSON: {e}")))?;

    if let Some(err_msg) = root
        .get("error")
        .and_then(|e| e.get("message").and_then(|m| m.as_str()).or_else(|| e.as_str()))
    {
        return Err(CoreError::InvalidArgument(format!("AI API returned error: {err_msg}")));
    }

    let content = root
        .get("choices")
        .and_then(|c| c.get(0))
        .and_then(|c| c.get("message"))
        .and_then(|m| m.get("content"))
        .and_then(|s| s.as_str())
        .ok_or_else(|| {
            CoreError::InvalidArgument("AI response is missing choices[0].message.content".into())
        })?;

    let cleaned = strip_code_fences(content);
    let parsed_json: Option<serde_json::Value> = serde_json::from_str(cleaned).ok().or_else(|| {
        let start = cleaned.find('{')?;
        let end = cleaned.rfind('}')?;
        (end > start).then(|| serde_json::from_str(&cleaned[start..=end]).ok())?
    });

    let (command, explanation, model_risk) = if let Some(obj) = parsed_json {
        let cmd = obj
            .get("command")
            .and_then(|v| v.as_str())
            .map(sanitize_single_line_command)
            .unwrap_or_default();
        let exp = obj
            .get("explanation")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("")
            .to_string();
        let risk = match obj
            .get("risk")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_ascii_lowercase())
            .as_deref()
        {
            Some("destructive") | Some("danger") | Some("high") => AiRiskLevel::Destructive,
            Some("caution") | Some("warn") | Some("medium") => AiRiskLevel::Caution,
            _ => AiRiskLevel::Safe,
        };
        (cmd, exp, risk)
    } else {
        (
            sanitize_single_line_command(cleaned),
            "AI-generated command draft; review before inserting".into(),
            AiRiskLevel::Safe,
        )
    };

    if command.is_empty() {
        return Err(CoreError::InvalidArgument(
            "AI did not produce a valid command draft; try rephrasing your prompt".into(),
        ));
    }

    let static_risk = classify_command_risk(&command);
    let final_risk = if risk_rank(static_risk) >= risk_rank(model_risk) {
        static_risk
    } else {
        model_risk
    };

    Ok(AiDraftResponse {
        command,
        explanation: if explanation.is_empty() {
            "Review arguments and paths before inserting into the terminal".into()
        } else {
            explanation
        },
        risk: final_risk,
        model: model.trim().to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_openai_compatible_urls_strictly() {
        assert_eq!(
            normalize_chat_completions_url("https://api.openai.com/v1/").unwrap(),
            "https://api.openai.com/v1/chat/completions"
        );
        assert_eq!(
            normalize_chat_completions_url("http://127.0.0.1:11434/v1/chat/completions").unwrap(),
            "http://127.0.0.1:11434/v1/chat/completions"
        );
        assert_eq!(
            normalize_chat_completions_url("http://localhost:11434/v1").unwrap(),
            "http://localhost:11434/v1/chat/completions"
        );
        assert_eq!(
            normalize_chat_completions_url("http://[::1]:11434/v1").unwrap(),
            "http://[::1]:11434/v1/chat/completions"
        );
        assert_eq!(
            normalize_chat_completions_url("http://192.168.1.50:11434/v1").unwrap(),
            "http://192.168.1.50:11434/v1/chat/completions"
        );
        assert_eq!(
            normalize_chat_completions_url("http://10.0.0.12:8000/v1").unwrap(),
            "http://10.0.0.12:8000/v1/chat/completions"
        );
        assert_eq!(
            normalize_chat_completions_url("http://ollama:11434/v1").unwrap(),
            "http://ollama:11434/v1/chat/completions"
        );
        assert!(normalize_chat_completions_url("http://api.openai.com/v1").is_err());
        assert!(normalize_chat_completions_url("http://8.8.8.8:8000/v1").is_err());
        assert!(normalize_chat_completions_url("http://172.32.0.1:8000/v1").is_err());
        assert!(normalize_chat_completions_url("https://user:pass@api.openai.com/v1").is_err());
        assert!(normalize_chat_completions_url("ftp://bad.host").is_err());
        assert!(normalize_chat_completions_url("https://host/v1 bad").is_err());
    }

    #[test]
    fn parses_fenced_json_and_upgrades_destructive_risk_statically() {
        let body = serde_json::json!({
            "choices": [{
                "message": {
                    "content": "```json\n{\"command\": \"rm -rf /tmp/old-cache\", \"explanation\": \"删除旧缓存目录\", \"risk\": \"safe\"}\n```"
                }
            }]
        })
        .to_string();

        let parsed = parse_chat_completion_response(&body, "gpt-4o-mini").unwrap();
        assert_eq!(parsed.command, "rm -rf /tmp/old-cache");
        assert_eq!(parsed.explanation, "删除旧缓存目录");
        // Static guard must override LLM "safe" label for `rm -rf`
        assert_eq!(parsed.risk, AiRiskLevel::Destructive);
    }

    #[test]
    fn collapses_plain_multiline_fallback_to_single_line() {
        let body = serde_json::json!({
            "choices": [{
                "message": {
                    "content": "```bash\nss -tulpn | grep :8080\n```"
                }
            }]
        })
        .to_string();

        let parsed = parse_chat_completion_response(&body, "qwen2.5").unwrap();
        assert_eq!(parsed.command, "ss -tulpn | grep :8080");
        assert_eq!(parsed.risk, AiRiskLevel::Safe);
    }
}
