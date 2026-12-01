use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use ssh_core::error::{CoreError, ErrorPayload};
use ssh_core::sftp::{
    cleanup_partial_download, ConflictPolicy, DownloadOutcome, ListDirResult, RemoteTextFile,
    TransferProgress, TransferSignal, UploadOutcome, MAX_INLINE_EDIT_BYTES,
};
use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tokio::sync::mpsc;

use crate::mobile_fs;
use crate::state::{ActiveTransferControl, AppState};

#[tauri::command]
pub async fn sftp_home_dir(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<String, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;
    managed
        .sftp
        .home_dir()
        .await
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub async fn sftp_list_dir(
    session_id: String,
    dir_path: String,
    max_entries: Option<usize>,
    bypass_cache: Option<bool>,
    state: State<'_, AppState>,
) -> Result<ListDirResult, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;
    managed
        .sftp
        .list_dir(
            &dir_path,
            max_entries.unwrap_or(1000),
            bypass_cache.unwrap_or(true),
        )
        .await
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub async fn sftp_mkdir(
    session_id: String,
    path: String,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;
    managed
        .sftp
        .create_dir(&path)
        .await
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub async fn sftp_rename(
    session_id: String,
    old_path: String,
    new_path: String,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;
    managed
        .sftp
        .rename_path(&old_path, &new_path)
        .await
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub async fn sftp_chmod(
    session_id: String,
    path: String,
    mode: u32,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;
    managed
        .sftp
        .chmod_path(&path, mode)
        .await
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub async fn sftp_delete(
    session_id: String,
    path: String,
    is_dir: bool,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;
    managed
        .sftp
        .delete_path(&path, is_dir)
        .await
        .map_err(|e| ErrorPayload::from(&e))
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn sftp_upload(
    app: AppHandle,
    session_id: String,
    local_path: String,
    remote_path: String,
    is_dir: bool,
    conflict_policy: ConflictPolicy,
    transfer_id: String,
    resume: Option<bool>,
    on_progress: Channel<TransferProgress>,
    state: State<'_, AppState>,
) -> Result<UploadOutcome, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;

    let signal = Arc::new(TransferSignal::new());
    let dir_cancel = Arc::new(AtomicBool::new(false));
    state.active_transfers.write().await.insert(
        transfer_id.clone(),
        ActiveTransferControl {
            signal: Arc::clone(&signal),
            dir_cancel: Arc::clone(&dir_cancel),
        },
    );

    let (prog_tx, mut prog_rx) = mpsc::unbounded_channel::<TransferProgress>();
    let forward = tokio::spawn(async move {
        while let Some(ev) = prog_rx.recv().await {
            if on_progress.send(ev).is_err() {
                break;
            }
        }
    });

    let result = if mobile_fs::is_uri_path(&local_path) {
        if is_dir {
            Err(CoreError::InvalidArgument(
                "mobile content:// URIs currently support single/multi-file uploads rather than recursive folders".into(),
            ))
        } else {
            match mobile_fs::open_uri_read(&app, &local_path) {
                Ok((std_file, total_bytes)) => {
                    let reader = tokio::fs::File::from_std(std_file);
                    managed
                        .sftp
                        .upload_stream(
                            reader,
                            total_bytes,
                            &remote_path,
                            conflict_policy,
                            transfer_id.clone(),
                            signal,
                            Some(prog_tx),
                        )
                        .await
                }
                Err(err) => Err(err),
            }
        }
    } else {
        let local = PathBuf::from(&local_path);
        if is_dir {
            managed
                .sftp
                .upload_dir_recursive(
                    &local,
                    &remote_path,
                    conflict_policy,
                    transfer_id.clone(),
                    dir_cancel,
                    Some(prog_tx),
                )
                .await
        } else {
            managed
                .sftp
                .upload_file_resumable(
                    &local,
                    &remote_path,
                    conflict_policy,
                    transfer_id.clone(),
                    signal,
                    resume.unwrap_or(true),
                    Some(prog_tx),
                )
                .await
        }
    };

    state.active_transfers.write().await.remove(&transfer_id);
    let _ = forward.await;

    result.map_err(|e| ErrorPayload::from(&e))
}

#[allow(clippy::too_many_arguments)]
#[tauri::command]
pub async fn sftp_download(
    app: AppHandle,
    session_id: String,
    remote_path: String,
    local_path: String,
    is_dir: Option<bool>,
    transfer_id: String,
    resume: Option<bool>,
    on_progress: Channel<TransferProgress>,
    state: State<'_, AppState>,
) -> Result<DownloadOutcome, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;

    let signal = Arc::new(TransferSignal::new());
    let dir_cancel = Arc::new(AtomicBool::new(false));
    state.active_transfers.write().await.insert(
        transfer_id.clone(),
        ActiveTransferControl {
            signal: Arc::clone(&signal),
            dir_cancel: Arc::clone(&dir_cancel),
        },
    );

    let (prog_tx, mut prog_rx) = mpsc::unbounded_channel::<TransferProgress>();
    let forward = tokio::spawn(async move {
        while let Some(ev) = prog_rx.recv().await {
            if on_progress.send(ev).is_err() {
                break;
            }
        }
    });

    let result = if mobile_fs::is_uri_path(&local_path) {
        if is_dir.unwrap_or(false) {
            Err(CoreError::InvalidArgument(
                "mobile content:// URIs support single-file downloads".into(),
            ))
        } else {
            match mobile_fs::open_uri_write(&app, &local_path) {
                Ok(std_file) => {
                    let writer = tokio::fs::File::from_std(std_file);
                    managed
                        .sftp
                        .download_stream(
                            &remote_path,
                            writer,
                            local_path.clone(),
                            transfer_id.clone(),
                            signal,
                            Some(prog_tx),
                        )
                        .await
                }
                Err(err) => Err(err),
            }
        }
    } else {
        let local = PathBuf::from(&local_path);
        if is_dir.unwrap_or(false) {
            managed
                .sftp
                .download_dir_recursive(
                    &remote_path,
                    &local,
                    transfer_id.clone(),
                    dir_cancel,
                    Some(prog_tx),
                )
                .await
        } else {
            managed
                .sftp
                .download_file_resumable(
                    &remote_path,
                    &local,
                    transfer_id.clone(),
                    signal,
                    resume.unwrap_or(true),
                    Some(prog_tx),
                )
                .await
        }
    };

    state.active_transfers.write().await.remove(&transfer_id);
    let _ = forward.await;

    result.map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub fn sftp_default_download_path(
    app: AppHandle,
    file_name: String,
) -> Result<String, ErrorPayload> {
    let safe_name: String = file_name
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            _ => c,
        })
        .collect();
    let final_name = if safe_name.trim().is_empty() {
        "download.bin".to_string()
    } else {
        safe_name
    };

    let base_dir = app
        .path()
        .download_dir()
        .or_else(|_| app.path().document_dir())
        .or_else(|_| app.path().app_data_dir().map(|d| d.join("downloads")))
        .map_err(|e| ErrorPayload::from(&CoreError::InvalidArgument(e.to_string())))?;

    let _ = std::fs::create_dir_all(&base_dir);
    Ok(base_dir.join(final_name).to_string_lossy().to_string())
}

#[tauri::command]
pub fn sftp_stat_local_is_dir(local_path: String) -> bool {
    if mobile_fs::is_uri_path(&local_path) {
        return false;
    }
    PathBuf::from(local_path).is_dir()
}

#[tauri::command]
pub async fn sftp_pause_transfer(
    transfer_id: String,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    if let Some(ctrl) = state.active_transfers.read().await.get(&transfer_id) {
        ctrl.signal.request_pause();
    }
    Ok(())
}

#[tauri::command]
pub async fn sftp_cancel_transfer(
    transfer_id: String,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    if let Some(ctrl) = state.active_transfers.read().await.get(&transfer_id) {
        ctrl.signal.request_cancel();
        ctrl.dir_cancel.store(true, Ordering::Release);
    }
    Ok(())
}

#[tauri::command]
pub async fn sftp_discard_partial(
    session_id: String,
    direction: String,
    remote_path: String,
    local_path: String,
    state: State<'_, AppState>,
) -> Result<usize, ErrorPayload> {
    if direction == "download" {
        return cleanup_partial_download(&PathBuf::from(local_path))
            .await
            .map_err(|e| ErrorPayload::from(&e));
    }
    if let Some(managed) = state.sessions.read().await.get(&session_id).cloned() {
        return managed
            .sftp
            .cleanup_partial_upload(&remote_path)
            .await
            .map_err(|e| ErrorPayload::from(&e));
    }
    Ok(0)
}

#[tauri::command]
pub async fn sftp_read_text_file(
    session_id: String,
    remote_path: String,
    state: State<'_, AppState>,
) -> Result<RemoteTextFile, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;
    managed
        .sftp
        .read_text_file(&remote_path, MAX_INLINE_EDIT_BYTES)
        .await
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub async fn sftp_write_text_file(
    session_id: String,
    remote_path: String,
    content: String,
    state: State<'_, AppState>,
) -> Result<UploadOutcome, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;
    managed
        .sftp
        .write_text_file_atomic(&remote_path, &content)
        .await
        .map_err(|e| ErrorPayload::from(&e))
}
