use ssh_core::ai::{AiDraftRequest, AiDraftResponse, AI_API_KEY_SECRET_REF};
use ssh_core::error::{CoreError, ErrorPayload};
use ssh_core::secret::SecretStore;
use tauri::State;

use crate::state::AppState;

#[tauri::command]
pub fn ai_set_api_key(
    api_key: Option<String>,
    state: State<'_, AppState>,
) -> Result<bool, ErrorPayload> {
    match api_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        Some(key) => {
            state
                .secrets
                .set(AI_API_KEY_SECRET_REF, key.as_bytes())
                .map_err(|e| ErrorPayload::from(&e))?;
            Ok(true)
        }
        None => {
            state
                .secrets
                .delete(AI_API_KEY_SECRET_REF)
                .map_err(|e| ErrorPayload::from(&e))?;
            Ok(false)
        }
    }
}

#[tauri::command]
pub fn ai_has_api_key(state: State<'_, AppState>) -> Result<bool, ErrorPayload> {
    match state.secrets.get(AI_API_KEY_SECRET_REF) {
        Ok(Some(bytes)) => Ok(!bytes.is_empty()),
        Ok(None) => Ok(false),
        Err(CoreError::VaultLocked) => Ok(false),
        Err(e) => Err(ErrorPayload::from(&e)),
    }
}

#[tauri::command]
pub async fn ai_generate_draft(
    base_url: String,
    model: String,
    prompt: String,
    os_hint: Option<String>,
    cwd: Option<String>,
    state: State<'_, AppState>,
) -> Result<AiDraftResponse, ErrorPayload> {
    let trimmed_prompt = prompt.trim();
    if trimmed_prompt.is_empty() {
        return Err(ErrorPayload::from(&CoreError::InvalidArgument(
            "请输入需要生成命令的自然语言描述".into(),
        )));
    }
    if model.trim().is_empty() {
        return Err(ErrorPayload::from(&CoreError::InvalidArgument(
            "请在「设置 → AI 命令草稿」中填写模型名称".into(),
        )));
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        let _ = (base_url, os_hint, cwd, state);
        Err(ErrorPayload::from(&CoreError::InvalidArgument(
            "当前移动端暂未启用内置 AI 请求代理，请在桌面端使用或手动输入命令".into(),
        )))
    }

    #[cfg(not(any(target_os = "android", target_os = "ios")))]
    {
        use ssh_core::ai::{
            build_chat_completion_payload, normalize_chat_completions_url,
            parse_chat_completion_response,
        };
        use std::time::Duration;

        let endpoint =
            normalize_chat_completions_url(&base_url).map_err(|e| ErrorPayload::from(&e))?;

        let api_key = match state.secrets.get(AI_API_KEY_SECRET_REF) {
            Ok(Some(bytes)) => String::from_utf8(bytes.to_vec()).ok(),
            Ok(None) => None,
            Err(CoreError::VaultLocked) => {
                return Err(ErrorPayload::from(&CoreError::VaultLocked));
            }
            Err(e) => return Err(ErrorPayload::from(&e)),
        };

        let _ = rustls::crypto::ring::default_provider().install_default();
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(25))
            .build()
            .map_err(|e| ErrorPayload::from(&CoreError::InvalidArgument(format!("HTTP 客户端初始化失败: {e}"))))?;

        let payload = build_chat_completion_payload(
            &model,
            &AiDraftRequest {
                prompt: trimmed_prompt.to_string(),
                os_hint,
                cwd,
            },
        );

        let mut req_builder = client
            .post(&endpoint)
            .header("Content-Type", "application/json")
            .json(&payload);

        if let Some(key) = api_key.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            req_builder = req_builder.bearer_auth(key);
        }

        let resp = req_builder
            .send()
            .await
            .map_err(|e| ErrorPayload::from(&CoreError::InvalidArgument(format!("请求 AI 服务失败: {e}"))))?;

        let status = resp.status();
        let body = resp
            .text()
            .await
            .map_err(|e| ErrorPayload::from(&CoreError::InvalidArgument(format!("读取 AI 响应失败: {e}"))))?;

        if !status.is_success() {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&body) {
                if let Some(msg) = parsed
                    .get("error")
                    .and_then(|e| e.get("message").and_then(|m| m.as_str()))
                {
                    return Err(ErrorPayload::from(&CoreError::InvalidArgument(format!(
                        "AI 接口 HTTP {}: {}",
                        status.as_u16(),
                        msg
                    ))));
                }
            }
            return Err(ErrorPayload::from(&CoreError::InvalidArgument(format!(
                "AI 接口返回 HTTP {}",
                status.as_u16()
            ))));
        }

        parse_chat_completion_response(&body, &model).map_err(|e| ErrorPayload::from(&e))
    }
}
