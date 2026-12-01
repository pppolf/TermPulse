pub use transfer::cleanup_partial_download;

mod editor;
mod meta;
mod transfer;

use std::collections::HashMap;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use russh::client::Handle;
use russh::ChannelMsg;
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::client::{Config as SftpConfig, SftpSession};
use russh_sftp::protocol::StatusCode;
use serde::{Deserialize, Serialize};
use tokio::sync::{OnceCell, RwLock};

use crate::error::CoreError;
use crate::ssh::session::SshClientHandler;

pub(super) const DEFAULT_META_TIMEOUT_SECS: u64 = 2;
const DEFAULT_TRANSFER_TIMEOUT_SECS: u64 = 45;
const DEFAULT_CACHE_TTL_SECS: u64 = 30;
pub(super) const STREAM_CHUNK_BYTES: usize = 256 * 1024;
pub(super) const DIR_TRANSFER_CONCURRENCY: usize = 6;
pub const MAX_INLINE_EDIT_BYTES: usize = 2 * 1024 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SftpEntryKind {
    File,
    Dir,
    Symlink,
    Other,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SftpEntry {
    pub name: String,
    pub full_path: String,
    pub kind: SftpEntryKind,
    pub is_dir: bool,
    pub size: Option<u64>,
    pub permissions: Option<u32>,
    pub modified_at: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub link_target: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ListDirResult {
    pub dir_path: String,
    pub entries: Vec<SftpEntry>,
    pub truncated: bool,
    pub total_seen: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConflictPolicy {
    FailIfExists,
    Overwrite,
    Rename,
}

const SIGNAL_RUNNING: u8 = 0;
const SIGNAL_PAUSED: u8 = 1;
const SIGNAL_CANCELLED: u8 = 2;

/// Cooperative pause/cancel controller for SFTP transfers.
/// - `request_pause()`: flushes and closes the `.part` temp file while preserving it on disk for resume.
/// - `request_cancel()`: aborts immediately and deletes the `.part` temp file (preserving AC-07).
#[derive(Debug, Default)]
pub struct TransferSignal {
    state: AtomicU8,
}

impl TransferSignal {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn request_pause(&self) {
        let _ = self.state.compare_exchange(
            SIGNAL_RUNNING,
            SIGNAL_PAUSED,
            Ordering::AcqRel,
            Ordering::Acquire,
        );
    }

    pub fn request_cancel(&self) {
        self.state.store(SIGNAL_CANCELLED, Ordering::Release);
    }

    pub fn is_paused(&self) -> bool {
        self.state.load(Ordering::Acquire) == SIGNAL_PAUSED
    }

    pub fn is_cancelled(&self) -> bool {
        self.state.load(Ordering::Acquire) == SIGNAL_CANCELLED
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgress {
    pub transfer_id: String,
    pub transferred_bytes: u64,
    pub total_bytes: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resumed_from_bytes: Option<u64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files_done: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub files_total: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_file: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RemoteTextFile {
    pub remote_path: String,
    pub content: String,
    pub size_bytes: u64,
    pub permissions: Option<u32>,
    pub modified_at: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UploadOutcome {
    pub remote_path: String,
    pub bytes_written: u64,
    pub atomic_replaced: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resumed_from_bytes: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadOutcome {
    pub local_path: String,
    pub bytes_written: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resumed_from_bytes: Option<u64>,
}

pub(super) struct CachedDir {
    pub(super) fetched_at: Instant,
    pub(super) result: ListDirResult,
}

/// Manages two isolated SFTP channels over a single shared SSH connection:
/// - `meta`: low-latency directory listings & path completion (2s timeout + TTL cache)
/// - `transfer`: streaming file uploads/downloads (atomic temp-file replacement & cancel)
pub struct DualSftpClient {
    ssh_handle: Arc<Handle<SshClientHandler>>,
    meta_session: OnceCell<Arc<SftpSession>>,
    transfer_session: OnceCell<Arc<SftpSession>>,
    pub(super) dir_cache: RwLock<HashMap<String, CachedDir>>,
    pub(super) cache_ttl: Duration,
}

impl DualSftpClient {
    pub fn new(ssh_handle: Arc<Handle<SshClientHandler>>) -> Self {
        Self {
            ssh_handle,
            meta_session: OnceCell::new(),
            transfer_session: OnceCell::new(),
            dir_cache: RwLock::new(HashMap::new()),
            cache_ttl: Duration::from_secs(DEFAULT_CACHE_TTL_SECS),
        }
    }

    async fn open_sftp_channel(
        handle: &Handle<SshClientHandler>,
        cfg: SftpConfig,
    ) -> Result<Arc<SftpSession>, CoreError> {
        let mut channel = handle
            .channel_open_session()
            .await
            .map_err(|e| CoreError::ChannelFailed(e.to_string()))?;

        channel
            .request_subsystem(true, "sftp")
            .await
            .map_err(|e| CoreError::SftpUnavailable(e.to_string()))?;

        // Wait explicitly for subsystem confirmation so SFTP-disabled servers fail immediately.
        let confirm = tokio::time::timeout(
            Duration::from_secs(cfg.request_timeout_secs.max(2)),
            async {
                loop {
                    match channel.wait().await {
                        Some(ChannelMsg::Success) => return Ok(()),
                        Some(ChannelMsg::Failure) => {
                            return Err(CoreError::SftpUnavailable(
                                "remote server rejected SFTP subsystem request".into(),
                            ));
                        }
                        Some(ChannelMsg::Close | ChannelMsg::Eof) | None => {
                            return Err(CoreError::SftpUnavailable(
                                "SFTP channel closed during subsystem negotiation".into(),
                            ));
                        }
                        Some(_) => {}
                    }
                }
            },
        )
        .await;

        match confirm {
            Ok(Ok(())) => {}
            Ok(Err(err)) => return Err(err),
            Err(_) => {
                return Err(CoreError::Timeout(
                    "timed out waiting for SFTP subsystem confirmation".into(),
                ));
            }
        }

        let session = SftpSession::new_with_config(channel.into_stream(), cfg)
            .await
            .map_err(|e| map_sftp_error(e, "sftp_init"))?;

        Ok(Arc::new(session))
    }

    pub(super) async fn meta(&self) -> Result<Arc<SftpSession>, CoreError> {
        self.meta_session
            .get_or_try_init(|| async {
                Self::open_sftp_channel(
                    &self.ssh_handle,
                    SftpConfig {
                        max_packet_len: 128 * 1024,
                        max_concurrent_reads: 4,
                        max_concurrent_writes: 4,
                        max_write_packet_len: 32 * 1024,
                        request_timeout_secs: DEFAULT_META_TIMEOUT_SECS,
                    },
                )
                .await
            })
            .await
            .cloned()
    }

    pub(super) async fn transfer(&self) -> Result<Arc<SftpSession>, CoreError> {
        self.transfer_session
            .get_or_try_init(|| async {
                Self::open_sftp_channel(
                    &self.ssh_handle,
                    SftpConfig {
                        max_packet_len: 256 * 1024,
                        max_concurrent_reads: 16,
                        max_concurrent_writes: 16,
                        max_write_packet_len: 64 * 1024,
                        request_timeout_secs: DEFAULT_TRANSFER_TIMEOUT_SECS,
                    },
                )
                .await
            })
            .await
            .cloned()
    }

    pub async fn invalidate_cache(&self, dir_path: Option<&str>) {
        let mut cache = self.dir_cache.write().await;
        match dir_path {
            Some(path) => {
                cache.remove(&normalize_posix_dir(path));
            }
            None => cache.clear(),
        }
    }
}

pub(super) fn map_sftp_error(err: SftpError, path: &str) -> CoreError {
    match err {
        SftpError::Status(status) => match status.status_code {
            StatusCode::PermissionDenied => {
                CoreError::SftpPermissionDenied(format!("{path}: {}", status.error_message))
            }
            StatusCode::NoSuchFile => {
                CoreError::SftpNotFound(format!("{path}: {}", status.error_message))
            }
            _ => CoreError::SftpFailed(format!(
                "{path}: {} ({})",
                status.error_message, status.status_code
            )),
        },
        SftpError::Timeout => CoreError::Timeout(format!("SFTP request timed out on {path}")),
        other => CoreError::SftpFailed(format!("{path}: {other}")),
    }
}

pub(super) fn normalize_posix_dir(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed.is_empty() || trimmed == "/" {
        return "/".to_string();
    }
    let without_trailing = trimmed.trim_end_matches('/');
    if without_trailing.is_empty() {
        "/".to_string()
    } else {
        without_trailing.to_string()
    }
}

pub(super) fn normalize_posix_file(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed == "/" {
        "/".to_string()
    } else {
        trimmed.trim_end_matches('/').to_string()
    }
}

pub(super) fn join_posix_path(dir: &str, name: &str) -> String {
    if dir == "/" {
        format!("/{name}")
    } else {
        format!("{dir}/{name}")
    }
}

pub(super) fn split_posix_parent(path: &str) -> (String, String) {
    match path.rsplit_once('/') {
        Some(("", name)) => ("/".to_string(), name.to_string()),
        Some((parent, name)) => (parent.to_string(), name.to_string()),
        None => (".".to_string(), path.to_string()),
    }
}
