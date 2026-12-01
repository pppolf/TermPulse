use serde::Deserialize;
use ssh_core::db::PortForwardRule;
use ssh_core::error::{CoreError, ErrorPayload};
use ssh_core::ssh::{ActivePortForwardInfo, StartPortForwardSpec};
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PortForwardRuleUpsertRequest {
    pub id: Option<String>,
    pub host_id: String,
    pub name: String,
    pub kind: String,
    pub bind_host: Option<String>,
    pub bind_port: u16,
    pub target_host: Option<String>,
    pub target_port: Option<u16>,
    pub auto_start: Option<bool>,
}

#[tauri::command]
pub fn port_forward_rule_list(
    host_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<PortForwardRule>, ErrorPayload> {
    state
        .db
        .list_port_forward_rules(&host_id)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn port_forward_rule_upsert(
    request: PortForwardRuleUpsertRequest,
    state: State<'_, AppState>,
) -> Result<PortForwardRule, ErrorPayload> {
    let rule = PortForwardRule {
        id: request.id.unwrap_or_default(),
        host_id: request.host_id,
        name: request.name,
        kind: request.kind,
        bind_host: request.bind_host.unwrap_or_else(|| "127.0.0.1".into()),
        bind_port: request.bind_port,
        target_host: request.target_host.unwrap_or_else(|| "127.0.0.1".into()),
        target_port: request.target_port.unwrap_or(0),
        auto_start: request.auto_start.unwrap_or(false),
        created_at: 0,
        updated_at: 0,
    };
    state
        .db
        .upsert_port_forward_rule(rule)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn port_forward_rule_delete(
    id: String,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    state
        .db
        .delete_port_forward_rule(&id)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub async fn port_forward_list_active(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<Vec<ActivePortForwardInfo>, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;

    Ok(managed.forwards.list_active().await)
}

#[tauri::command]
pub async fn port_forward_start(
    session_id: String,
    spec: StartPortForwardSpec,
    state: State<'_, AppState>,
) -> Result<ActivePortForwardInfo, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;

    managed
        .forwards
        .start(spec)
        .await
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub async fn port_forward_stop(
    session_id: String,
    forward_id: String,
    state: State<'_, AppState>,
) -> Result<bool, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;

    managed
        .forwards
        .stop(&forward_id)
        .await
        .map_err(|e| ErrorPayload::from(&e))
}
