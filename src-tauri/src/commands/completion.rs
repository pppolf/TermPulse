use serde::Serialize;
use ssh_core::db::{HistoryEntry, Snippet};
use ssh_core::error::{CoreError, ErrorPayload};
use ssh_core::history::{is_sensitive_or_ignored_command, HistoryCandidate};
use ssh_core::sftp::SftpEntry;
use tauri::State;

use crate::state::AppState;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemotePathListResponse {
    pub session_id: String,
    pub request_seq: u64,
    pub dir_path: String,
    pub entries: Vec<SftpEntry>,
    pub truncated: bool,
    pub total_seen: usize,
}

#[tauri::command]
pub async fn completion_list_path(
    session_id: String,
    request_seq: u64,
    dir_path: String,
    max_entries: Option<usize>,
    bypass_cache: Option<bool>,
    state: State<'_, AppState>,
) -> Result<RemotePathListResponse, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id.clone())))?;

    let limit = max_entries.unwrap_or(500);
    let listing = managed
        .sftp
        .list_dir(&dir_path, limit, bypass_cache.unwrap_or(false))
        .await
        .map_err(|e| ErrorPayload::from(&e))?;

    Ok(RemotePathListResponse {
        session_id,
        request_seq,
        dir_path: listing.dir_path,
        entries: listing.entries,
        truncated: listing.truncated,
        total_seen: listing.total_seen,
    })
}

#[tauri::command]
pub fn completion_query_history(
    query: String,
    host_id: Option<String>,
    username: Option<String>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<HistoryCandidate>, ErrorPayload> {
    Ok(state.history_index.query(
        &query,
        host_id.as_deref(),
        username.as_deref(),
        limit.unwrap_or(10),
    ))
}

#[tauri::command]
pub fn completion_record_history(
    host_id: String,
    username: String,
    command: String,
    state: State<'_, AppState>,
) -> Result<bool, ErrorPayload> {
    if is_sensitive_or_ignored_command(&command) {
        return Ok(false);
    }
    let Some(host) = state
        .db
        .get_host(&host_id)
        .map_err(|e| ErrorPayload::from(&e))?
    else {
        return Ok(false);
    };
    if !host.history_enabled {
        return Ok(false);
    }

    let entry = state
        .db
        .record_history(&host_id, &username, command.trim())
        .map_err(|e| ErrorPayload::from(&e))?;
    state.history_index.upsert_history_in_memory(entry);
    Ok(true)
}

#[tauri::command]
pub fn completion_list_history(
    host_id: Option<String>,
    limit: Option<usize>,
    state: State<'_, AppState>,
) -> Result<Vec<HistoryEntry>, ErrorPayload> {
    let mut all = state
        .db
        .list_all_history()
        .map_err(|e| ErrorPayload::from(&e))?;
    if let Some(hid) = host_id {
        all.retain(|e| e.host_id == hid);
    }
    all.truncate(limit.unwrap_or(200));
    Ok(all)
}

#[tauri::command]
pub fn completion_delete_history(
    id: String,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    state
        .db
        .delete_history_entry(&id)
        .map_err(|e| ErrorPayload::from(&e))?;
    state.history_index.remove_history_in_memory(&id);
    Ok(())
}

#[tauri::command]
pub fn completion_clear_history(
    host_id: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    state
        .db
        .clear_history(host_id.as_deref())
        .map_err(|e| ErrorPayload::from(&e))?;
    state
        .history_index
        .clear_history_in_memory(host_id.as_deref());
    Ok(())
}

#[tauri::command]
pub fn snippet_list(state: State<'_, AppState>) -> Result<Vec<Snippet>, ErrorPayload> {
    state.db.list_snippets().map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn snippet_upsert(
    id: Option<String>,
    title: String,
    command: String,
    scope_type: String,
    scope_id: Option<String>,
    tags: Option<Vec<String>>,
    state: State<'_, AppState>,
) -> Result<Snippet, ErrorPayload> {
    let saved = state
        .db
        .upsert_snippet(Snippet {
            id: id.unwrap_or_default(),
            title,
            command,
            scope_type,
            scope_id,
            tags: tags.unwrap_or_default(),
            use_count: 0,
            created_at: 0,
            updated_at: 0,
        })
        .map_err(|e| ErrorPayload::from(&e))?;
    let _ = state.history_index.reload_from_db(&state.db);
    Ok(saved)
}

#[tauri::command]
pub fn snippet_delete(id: String, state: State<'_, AppState>) -> Result<(), ErrorPayload> {
    state
        .db
        .delete_snippet(&id)
        .map_err(|e| ErrorPayload::from(&e))?;
    let _ = state.history_index.reload_from_db(&state.db);
    Ok(())
}
