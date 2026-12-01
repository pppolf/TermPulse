use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use russh::client::Handle;
use russh::ChannelMsg;
use russh_sftp::client::error::Error as SftpError;
use russh_sftp::client::{Config as SftpConfig, SftpSession};
use russh_sftp::protocol::{FileAttributes, FileType, OpenFlags, StatusCode};
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{mpsc, OnceCell, RwLock, Semaphore};
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::error::CoreError;
use crate::ssh::session::SshClientHandler;

const DEFAULT_META_TIMEOUT_SECS: u64 = 2;
const DEFAULT_TRANSFER_TIMEOUT_SECS: u64 = 45;
const DEFAULT_CACHE_TTL_SECS: u64 = 30;
const STREAM_CHUNK_BYTES: usize = 256 * 1024;
const DIR_TRANSFER_CONCURRENCY: usize = 6;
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

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TransferProgress {
    pub transfer_id: String,
    pub transferred_bytes: u64,
    pub total_bytes: u64,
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
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadOutcome {
    pub local_path: String,
    pub bytes_written: u64,
}

struct CachedDir {
    fetched_at: Instant,
    result: ListDirResult,
}

/// Manages two isolated SFTP channels over a single shared SSH connection:
/// - `meta`: low-latency directory listings & path completion (2s timeout + TTL cache)
/// - `transfer`: streaming file uploads/downloads (atomic temp-file replacement & cancel)
pub struct DualSftpClient {
    ssh_handle: Arc<Handle<SshClientHandler>>,
    meta_session: OnceCell<Arc<SftpSession>>,
    transfer_session: OnceCell<Arc<SftpSession>>,
    dir_cache: RwLock<HashMap<String, CachedDir>>,
    cache_ttl: Duration,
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

    async fn meta(&self) -> Result<Arc<SftpSession>, CoreError> {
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

    async fn transfer(&self) -> Result<Arc<SftpSession>, CoreError> {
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

    /// Lists entries in `dir_path` over the dedicated `SFTP-Meta` channel with bounded
    /// entry count (`max_entries`) and TTL caching so large uploads never stall completion.
    pub async fn list_dir(
        &self,
        dir_path: &str,
        max_entries: usize,
        bypass_cache: bool,
    ) -> Result<ListDirResult, CoreError> {
        let normalized = normalize_posix_dir(dir_path);
        let limit = max_entries.clamp(1, 5000);

        if !bypass_cache {
            let cache = self.dir_cache.read().await;
            if let Some(cached) = cache.get(&normalized) {
                if cached.fetched_at.elapsed() < self.cache_ttl
                    && (!cached.result.truncated || cached.result.entries.len() >= limit)
                {
                    let mut res = cached.result.clone();
                    if res.entries.len() > limit {
                        res.entries.truncate(limit);
                        res.truncated = true;
                    }
                    return Ok(res);
                }
            }
        }

        let meta = self.meta().await?;
        let read_dir = tokio::time::timeout(
            Duration::from_secs(DEFAULT_META_TIMEOUT_SECS.max(2)),
            meta.read_dir(normalized.clone()),
        )
        .await
        .map_err(|_| CoreError::Timeout(format!("SFTP list_dir timed out for {normalized}")))?
        .map_err(|e| map_sftp_error(e, &normalized))?;

        let mut all_entries: Vec<SftpEntry> = Vec::new();
        let mut total_seen = 0usize;

        for entry in read_dir {
            total_seen += 1;
            let name = entry.file_name().to_string();
            let full_path = join_posix_path(&normalized, &name);
            let attrs = entry.metadata();
            let ftype = entry.file_type();
            let kind = match ftype {
                FileType::Dir => SftpEntryKind::Dir,
                FileType::File => SftpEntryKind::File,
                FileType::Symlink => SftpEntryKind::Symlink,
                _ => SftpEntryKind::Other,
            };

            all_entries.push(SftpEntry {
                name,
                full_path,
                kind,
                is_dir: kind == SftpEntryKind::Dir,
                size: attrs.size,
                permissions: attrs.permissions,
                modified_at: attrs.mtime,
            });
        }

        // Deterministic sort: directories first, then lexicographical by name
        all_entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });

        let truncated = all_entries.len() > limit;
        if truncated {
            all_entries.truncate(limit);
        }

        // Resolve whether symlinks point to directories for modest directory sizes
        if all_entries.len() <= 200 {
            for item in &mut all_entries {
                if item.kind == SftpEntryKind::Symlink {
                    if let Ok(Ok(target_meta)) = tokio::time::timeout(
                        Duration::from_millis(400),
                        meta.metadata(item.full_path.clone()),
                    )
                    .await
                    {
                        item.is_dir = target_meta.file_type() == FileType::Dir;
                    }
                }
            }
        }

        let result = ListDirResult {
            dir_path: normalized.clone(),
            entries: all_entries,
            truncated,
            total_seen,
        };

        self.dir_cache.write().await.insert(
            normalized,
            CachedDir {
                fetched_at: Instant::now(),
                result: result.clone(),
            },
        );

        Ok(result)
    }

    /// Resolves the remote login home directory via SFTP `realpath(".")`.
    pub async fn home_dir(&self) -> Result<String, CoreError> {
        let meta = self.meta().await?;
        let path = meta
            .canonicalize(".")
            .await
            .map_err(|e| map_sftp_error(e, "."))?;
        Ok(normalize_posix_dir(path.as_ref()))
    }

    pub async fn create_dir(&self, path: &str) -> Result<(), CoreError> {
        let target = normalize_posix_file(path);
        let meta = self.meta().await?;
        meta.create_dir(target.clone())
            .await
            .map_err(|e| map_sftp_error(e, &target))?;
        let (parent, _) = split_posix_parent(&target);
        self.invalidate_cache(Some(&parent)).await;
        Ok(())
    }

    pub async fn rename_path(&self, old_path: &str, new_path: &str) -> Result<(), CoreError> {
        let old_norm = normalize_posix_file(old_path);
        let new_norm = normalize_posix_file(new_path);
        let meta = self.meta().await?;
        meta.rename(old_norm.clone(), new_norm.clone())
            .await
            .map_err(|e| map_sftp_error(e, &old_norm))?;
        let (p1, _) = split_posix_parent(&old_norm);
        let (p2, _) = split_posix_parent(&new_norm);
        self.invalidate_cache(Some(&p1)).await;
        self.invalidate_cache(Some(&p2)).await;
        Ok(())
    }

    /// Removes a remote file or recursively removes a remote directory.
    pub async fn delete_path(&self, path: &str, is_dir: bool) -> Result<(), CoreError> {
        let target = normalize_posix_file(path);
        if target == "/" {
            return Err(CoreError::InvalidArgument(
                "refusing to delete root directory `/`".into(),
            ));
        }
        let meta = self.meta().await?;
        if is_dir {
            Self::remove_dir_recursive_inner(&meta, &target).await?;
        } else {
            meta.remove_file(target.clone())
                .await
                .map_err(|e| map_sftp_error(e, &target))?;
        }
        let (parent, _) = split_posix_parent(&target);
        self.invalidate_cache(Some(&parent)).await;
        self.invalidate_cache(Some(&target)).await;
        Ok(())
    }

    fn remove_dir_recursive_inner<'a>(
        sftp: &'a SftpSession,
        dir_path: &'a str,
    ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Result<(), CoreError>> + Send + 'a>> {
        Box::pin(async move {
            let entries = sftp
                .read_dir(dir_path.to_string())
                .await
                .map_err(|e| map_sftp_error(e, dir_path))?;
            for entry in entries {
                let name = entry.file_name().to_string();
                let child = join_posix_path(dir_path, &name);
                if entry.file_type() == FileType::Dir {
                    Self::remove_dir_recursive_inner(sftp, &child).await?;
                } else {
                    sftp.remove_file(child.clone())
                        .await
                        .map_err(|e| map_sftp_error(e, &child))?;
                }
            }
            sftp.remove_dir(dir_path.to_string())
                .await
                .map_err(|e| map_sftp_error(e, dir_path))?;
            Ok(())
        })
    }

    /// Recursively uploads a local directory into `remote_dir` with bounded
    /// concurrency (6 parallel files) and accurate aggregate progress reporting.
    pub async fn upload_dir_recursive(
        &self,
        local_dir: &Path,
        remote_dir: &str,
        conflict_policy: ConflictPolicy,
        transfer_id: String,
        cancel_flag: Arc<AtomicBool>,
        progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    ) -> Result<UploadOutcome, CoreError> {
        let target_root = normalize_posix_dir(remote_dir);
        let transfer = self.transfer().await?;

        // 1. Pre-scan local tree (BFS top-down) to know exact total bytes & file count immediately
        let mut scan_queue = std::collections::VecDeque::new();
        scan_queue.push_back((local_dir.to_path_buf(), target_root.clone(), String::new()));
        let mut remote_dirs: Vec<String> = Vec::new();
        let mut files: Vec<(PathBuf, String, String, u64)> = Vec::new();
        let mut grand_total_bytes = 0u64;

        while let Some((cur_local, cur_remote, rel_prefix)) = scan_queue.pop_front() {
            if cancel_flag.load(Ordering::Acquire) {
                return Err(CoreError::TransferCancelled);
            }
            let mut entries = tokio::fs::read_dir(&cur_local).await?;
            while let Some(entry) = entries.next_entry().await? {
                let file_type = entry.file_type().await?;
                let name = entry.file_name().to_string_lossy().to_string();
                let child_remote = join_posix_path(&cur_remote, &name);
                let display_name = if rel_prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{rel_prefix}/{name}")
                };
                if file_type.is_dir() {
                    remote_dirs.push(child_remote.clone());
                    scan_queue.push_back((entry.path(), child_remote, display_name));
                } else if file_type.is_file() {
                    let size = entry.metadata().await.map(|m| m.len()).unwrap_or(0);
                    grand_total_bytes = grand_total_bytes.saturating_add(size);
                    files.push((entry.path(), child_remote, display_name, size));
                }
            }
        }

        let files_total = files.len();
        if let Some(tx) = &progress_tx {
            let _ = tx.send(TransferProgress {
                transfer_id: transfer_id.clone(),
                transferred_bytes: 0,
                total_bytes: grand_total_bytes,
                files_done: Some(0),
                files_total: Some(files_total),
                current_file: Some("准备远端目录…".into()),
            });
        }

        // 2. Create remote root & subdirectories top-down
        let root_existed = transfer
            .try_exists(target_root.clone())
            .await
            .map_err(|e| map_sftp_error(e, &target_root))?;
        if !root_existed {
            transfer
                .create_dir(target_root.clone())
                .await
                .map_err(|e| map_sftp_error(e, &target_root))?;
        }

        for dir in &remote_dirs {
            if cancel_flag.load(Ordering::Acquire) {
                return Err(CoreError::TransferCancelled);
            }
            if !root_existed {
                transfer
                    .create_dir(dir.clone())
                    .await
                    .map_err(|e| map_sftp_error(e, dir))?;
            } else if !transfer
                .try_exists(dir.clone())
                .await
                .map_err(|e| map_sftp_error(e, dir))?
            {
                transfer
                    .create_dir(dir.clone())
                    .await
                    .map_err(|e| map_sftp_error(e, dir))?;
            }
        }

        // 3. Upload files concurrently with shared cumulative byte/file progress
        let semaphore = Arc::new(Semaphore::new(DIR_TRANSFER_CONCURRENCY));
        let done_bytes = Arc::new(AtomicU64::new(0));
        let done_files = Arc::new(AtomicUsize::new(0));
        let mut join_set: JoinSet<Result<u64, CoreError>> = JoinSet::new();

        for (local_path, remote_path, display_name, _file_size) in files {
            let permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| CoreError::TransferCancelled)?;
            if cancel_flag.load(Ordering::Acquire) {
                drop(permit);
                join_set.abort_all();
                return Err(CoreError::TransferCancelled);
            }

            let sess = Arc::clone(&transfer);
            let cancel = Arc::clone(&cancel_flag);
            let tx = progress_tx.clone();
            let tid = transfer_id.clone();
            let done_b = Arc::clone(&done_bytes);
            let done_f = Arc::clone(&done_files);
            let fast_direct = !root_existed;

            join_set.spawn(async move {
                let _permit = permit;
                let written = upload_file_for_dir(
                    &sess,
                    &local_path,
                    &remote_path,
                    &display_name,
                    fast_direct,
                    conflict_policy,
                    tid,
                    cancel,
                    tx,
                    done_b,
                    done_f,
                    grand_total_bytes,
                    files_total,
                )
                .await?;
                Ok(written)
            });
        }

        let mut total_written = 0u64;
        while let Some(res) = join_set.join_next().await {
            match res {
                Ok(Ok(w)) => total_written += w,
                Ok(Err(err)) => {
                    cancel_flag.store(true, Ordering::Release);
                    join_set.abort_all();
                    return Err(err);
                }
                Err(join_err) => {
                    cancel_flag.store(true, Ordering::Release);
                    join_set.abort_all();
                    return Err(CoreError::SftpFailed(join_err.to_string()));
                }
            }
        }

        let (parent, _) = split_posix_parent(&target_root);
        self.invalidate_cache(Some(&parent)).await;
        self.invalidate_cache(Some(&target_root)).await;
        Ok(UploadOutcome {
            remote_path: target_root,
            bytes_written: total_written,
            atomic_replaced: false,
        })
    }

    /// Streams `local_path` to `remote_path` over the dedicated `SFTP-Transfer` channel.
    /// Writes to a sibling `.part` temporary file first, cleans it up on cancellation/error,
    /// and uses `posix-rename@openssh.com` for atomic overwrite when target exists.
    pub async fn upload_file(
        &self,
        local_path: &Path,
        remote_path: &str,
        conflict_policy: ConflictPolicy,
        transfer_id: String,
        cancel_flag: Arc<AtomicBool>,
        progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    ) -> Result<UploadOutcome, CoreError> {
        let mut local_file = tokio::fs::File::open(local_path).await?;
        let total_bytes = local_file.metadata().await?.len();

        let transfer = self.transfer().await?;
        let mut target_path = normalize_posix_file(remote_path);
        let mut target_exists = transfer
            .try_exists(target_path.clone())
            .await
            .map_err(|e| map_sftp_error(e, &target_path))?;

        if target_exists {
            match conflict_policy {
                ConflictPolicy::FailIfExists => {
                    return Err(CoreError::SftpTargetExists(target_path));
                }
                ConflictPolicy::Rename => {
                    target_path = find_available_remote_name(&transfer, &target_path).await?;
                    target_exists = false;
                }
                ConflictPolicy::Overwrite => {}
            }
        }

        let (parent_dir, file_name) = split_posix_parent(&target_path);
        let tmp_name = format!(".{file_name}.termpulse.{}.part", Uuid::new_v4());
        let tmp_path = join_posix_path(&parent_dir, &tmp_name);

        let mut remote_tmp = transfer
            .open_with_flags(
                tmp_path.clone(),
                OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
            )
            .await
            .map_err(|e| map_sftp_error(e, &tmp_path))?;

        let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
        let mut written = 0u64;

        loop {
            if cancel_flag.load(Ordering::Acquire) {
                let _ = remote_tmp.close().await;
                let _ = transfer.remove_file(tmp_path.clone()).await;
                return Err(CoreError::TransferCancelled);
            }

            let read_n = match local_file.read(&mut buf).await {
                Ok(n) => n,
                Err(err) => {
                    let _ = remote_tmp.close().await;
                    let _ = transfer.remove_file(tmp_path.clone()).await;
                    return Err(CoreError::Io(err));
                }
            };
            if read_n == 0 {
                break;
            }

            if let Err(err) = remote_tmp.write_all(&buf[..read_n]).await {
                let _ = remote_tmp.close().await;
                let _ = transfer.remove_file(tmp_path.clone()).await;
                return Err(CoreError::SftpFailed(err.to_string()));
            }

            written += read_n as u64;
            if let Some(tx) = &progress_tx {
                let _ = tx.send(TransferProgress {
                    transfer_id: transfer_id.clone(),
                    transferred_bytes: written,
                    total_bytes,
                    files_done: None,
                    files_total: None,
                    current_file: None,
                });
            }

            // Cooperative yield so concurrent SFTP-Meta requests interleave smoothly.
            tokio::task::yield_now().await;
        }

        if let Err(err) = remote_tmp.flush().await {
            let _ = remote_tmp.close().await;
            let _ = transfer.remove_file(tmp_path.clone()).await;
            return Err(CoreError::SftpFailed(err.to_string()));
        }
        remote_tmp
            .close()
            .await
            .map_err(|e| map_sftp_error(e.into(), &tmp_path))?;

        if cancel_flag.load(Ordering::Acquire) {
            let _ = transfer.remove_file(tmp_path.clone()).await;
            return Err(CoreError::TransferCancelled);
        }

        let atomic_replaced = if target_exists {
            match transfer
                .posix_rename(tmp_path.clone(), target_path.clone())
                .await
            {
                Ok(true) => true,
                Ok(false) => {
                    return Err(CoreError::SftpAtomicReplaceUnsupported {
                        temp_path: tmp_path,
                        target_path,
                    });
                }
                Err(err) => {
                    let _ = transfer.remove_file(tmp_path.clone()).await;
                    return Err(map_sftp_error(err, &target_path));
                }
            }
        } else {
            if let Err(err) = transfer
                .rename(tmp_path.clone(), target_path.clone())
                .await
            {
                let _ = transfer.remove_file(tmp_path.clone()).await;
                return Err(map_sftp_error(err, &target_path));
            }
            false
        };

        self.invalidate_cache(Some(&parent_dir)).await;

        Ok(UploadOutcome {
            remote_path: target_path,
            bytes_written: written,
            atomic_replaced,
        })
    }

    /// Streams `remote_path` to `local_path` via a local `.part` temp file, cleaning up
    /// on cancellation and renaming into place upon completion.
    pub async fn download_file(
        &self,
        remote_path: &str,
        local_path: &Path,
        transfer_id: String,
        cancel_flag: Arc<AtomicBool>,
        progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    ) -> Result<DownloadOutcome, CoreError> {
        let transfer = self.transfer().await?;
        let normalized_remote = normalize_posix_file(remote_path);
        let meta = transfer
            .metadata(normalized_remote.clone())
            .await
            .map_err(|e| map_sftp_error(e, &normalized_remote))?;
        let total_bytes = meta.size.unwrap_or(0);

        let mut remote_file = transfer
            .open(normalized_remote.clone())
            .await
            .map_err(|e| map_sftp_error(e, &normalized_remote))?;

        let parent = local_path.parent().unwrap_or_else(|| Path::new("."));
        tokio::fs::create_dir_all(parent).await?;
        let fname = local_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("download");
        let tmp_local = parent.join(format!(".{fname}.termpulse.{}.part", Uuid::new_v4()));

        let mut local_tmp = tokio::fs::File::create(&tmp_local).await?;
        let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
        let mut written = 0u64;

        loop {
            if cancel_flag.load(Ordering::Acquire) {
                drop(local_tmp);
                let _ = remote_file.close().await;
                let _ = tokio::fs::remove_file(&tmp_local).await;
                return Err(CoreError::TransferCancelled);
            }

            let read_n = match remote_file.read(&mut buf).await {
                Ok(n) => n,
                Err(err) => {
                    drop(local_tmp);
                    let _ = remote_file.close().await;
                    let _ = tokio::fs::remove_file(&tmp_local).await;
                    return Err(CoreError::SftpFailed(err.to_string()));
                }
            };
            if read_n == 0 {
                break;
            }

            if let Err(err) = local_tmp.write_all(&buf[..read_n]).await {
                drop(local_tmp);
                let _ = remote_file.close().await;
                let _ = tokio::fs::remove_file(&tmp_local).await;
                return Err(CoreError::Io(err));
            }

            written += read_n as u64;
            if let Some(tx) = &progress_tx {
                let _ = tx.send(TransferProgress {
                    transfer_id: transfer_id.clone(),
                    transferred_bytes: written,
                    total_bytes,
                    files_done: None,
                    files_total: None,
                    current_file: None,
                });
            }

            tokio::task::yield_now().await;
        }

        local_tmp.flush().await?;
        drop(local_tmp);
        let _ = remote_file.close().await;

        if cancel_flag.load(Ordering::Acquire) {
            let _ = tokio::fs::remove_file(&tmp_local).await;
            return Err(CoreError::TransferCancelled);
        }

        // On Windows `tokio::fs::rename` can fail if target exists; replace cleanly.
        if local_path.exists() {
            tokio::fs::remove_file(local_path).await?;
        }
        tokio::fs::rename(&tmp_local, local_path).await?;

        Ok(DownloadOutcome {
            local_path: local_path.to_string_lossy().to_string(),
            bytes_written: written,
        })
    }

    /// Recursively downloads a remote directory into `local_dir` with bounded
    /// concurrency and aggregate progress reporting.
    pub async fn download_dir_recursive(
        &self,
        remote_dir: &str,
        local_dir: &Path,
        transfer_id: String,
        cancel_flag: Arc<AtomicBool>,
        progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    ) -> Result<DownloadOutcome, CoreError> {
        let root_remote = normalize_posix_dir(remote_dir);
        tokio::fs::create_dir_all(local_dir).await?;

        let transfer = self.transfer().await?;
        let mut scan_queue = std::collections::VecDeque::new();
        scan_queue.push_back((root_remote, local_dir.to_path_buf(), String::new()));
        let mut files: Vec<(String, PathBuf, String, u64)> = Vec::new();
        let mut grand_total_bytes = 0u64;

        while let Some((cur_remote, cur_local, rel_prefix)) = scan_queue.pop_front() {
            if cancel_flag.load(Ordering::Acquire) {
                return Err(CoreError::TransferCancelled);
            }
            let entries = transfer
                .read_dir(cur_remote.clone())
                .await
                .map_err(|e| map_sftp_error(e, &cur_remote))?;

            for entry in entries {
                if cancel_flag.load(Ordering::Acquire) {
                    return Err(CoreError::TransferCancelled);
                }
                let name = entry.file_name().to_string();
                let child_remote = join_posix_path(&cur_remote, &name);
                let child_local = cur_local.join(&name);
                let display_name = if rel_prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{rel_prefix}/{name}")
                };

                match entry.file_type() {
                    FileType::Dir => {
                        tokio::fs::create_dir_all(&child_local).await?;
                        scan_queue.push_back((child_remote, child_local, display_name));
                    }
                    FileType::File => {
                        let size = entry.metadata().size.unwrap_or(0);
                        grand_total_bytes = grand_total_bytes.saturating_add(size);
                        files.push((child_remote, child_local, display_name, size));
                    }
                    _ => {}
                }
            }
        }

        let files_total = files.len();
        if let Some(tx) = &progress_tx {
            let _ = tx.send(TransferProgress {
                transfer_id: transfer_id.clone(),
                transferred_bytes: 0,
                total_bytes: grand_total_bytes,
                files_done: Some(0),
                files_total: Some(files_total),
                current_file: Some("准备下载…".into()),
            });
        }

        let semaphore = Arc::new(Semaphore::new(DIR_TRANSFER_CONCURRENCY));
        let done_bytes = Arc::new(AtomicU64::new(0));
        let done_files = Arc::new(AtomicUsize::new(0));
        let mut join_set: JoinSet<Result<u64, CoreError>> = JoinSet::new();

        for (remote_path, local_path, display_name, _size) in files {
            let permit = semaphore
                .clone()
                .acquire_owned()
                .await
                .map_err(|_| CoreError::TransferCancelled)?;
            if cancel_flag.load(Ordering::Acquire) {
                drop(permit);
                join_set.abort_all();
                return Err(CoreError::TransferCancelled);
            }

            let sess = Arc::clone(&transfer);
            let cancel = Arc::clone(&cancel_flag);
            let tx = progress_tx.clone();
            let tid = transfer_id.clone();
            let done_b = Arc::clone(&done_bytes);
            let done_f = Arc::clone(&done_files);

            join_set.spawn(async move {
                let _permit = permit;
                download_file_for_dir(
                    &sess,
                    &remote_path,
                    &local_path,
                    &display_name,
                    tid,
                    cancel,
                    tx,
                    done_b,
                    done_f,
                    grand_total_bytes,
                    files_total,
                )
                .await
            });
        }

        let mut total_written = 0u64;
        while let Some(res) = join_set.join_next().await {
            match res {
                Ok(Ok(w)) => total_written += w,
                Ok(Err(err)) => {
                    cancel_flag.store(true, Ordering::Release);
                    join_set.abort_all();
                    return Err(err);
                }
                Err(join_err) => {
                    cancel_flag.store(true, Ordering::Release);
                    join_set.abort_all();
                    return Err(CoreError::SftpFailed(join_err.to_string()));
                }
            }
        }

        Ok(DownloadOutcome {
            local_path: local_dir.to_string_lossy().to_string(),
            bytes_written: total_written,
        })
    }

    /// Reads a UTF-8 remote text file for inline editing, rejecting directories,
    /// files larger than `max_bytes`, and binary files containing NUL bytes.
    pub async fn read_text_file(
        &self,
        remote_path: &str,
        max_bytes: usize,
    ) -> Result<RemoteTextFile, CoreError> {
        let normalized = normalize_posix_file(remote_path);
        let transfer = self.transfer().await?;
        let meta = transfer
            .metadata(normalized.clone())
            .await
            .map_err(|e| map_sftp_error(e, &normalized))?;

        if meta.file_type() == FileType::Dir {
            return Err(CoreError::InvalidArgument(format!(
                "{normalized} is a directory"
            )));
        }

        let size = meta.size.unwrap_or(0);
        if size as usize > max_bytes {
            return Err(CoreError::InvalidArgument(format!(
                "文件过大（{} KB），在线编辑器上限为 {} KB，请先下载到本地修改",
                size / 1024,
                max_bytes / 1024
            )));
        }

        let mut file = transfer
            .open(normalized.clone())
            .await
            .map_err(|e| map_sftp_error(e, &normalized))?;

        let mut raw = Vec::with_capacity((size as usize).min(max_bytes));
        let mut chunk = vec![0u8; 64 * 1024];
        loop {
            let n = file
                .read(&mut chunk)
                .await
                .map_err(|e| CoreError::SftpFailed(e.to_string()))?;
            if n == 0 {
                break;
            }
            if raw.len() + n > max_bytes {
                let _ = file.close().await;
                return Err(CoreError::InvalidArgument(format!(
                    "文件超过在线编辑大小限制（{} KB）",
                    max_bytes / 1024
                )));
            }
            raw.extend_from_slice(&chunk[..n]);
        }
        let _ = file.close().await;

        if raw.contains(&0u8) {
            return Err(CoreError::InvalidArgument(
                "检测到二进制文件（含 NUL 字节），请使用下载功能处理".into(),
            ));
        }

        let content = String::from_utf8(raw).map_err(|_| {
            CoreError::InvalidArgument(
                "文件不是有效的 UTF-8 文本编码，暂不支持在线编辑".into(),
            )
        })?;

        Ok(RemoteTextFile {
            remote_path: normalized,
            size_bytes: content.len() as u64,
            content,
            permissions: meta.permissions,
            modified_at: meta.mtime,
        })
    }

    /// Atomically saves UTF-8 text content back to `remote_path` via a sibling `.part`
    /// temp file + `posix-rename@openssh.com`, preserving original POSIX permissions.
    pub async fn write_text_file_atomic(
        &self,
        remote_path: &str,
        content: &str,
    ) -> Result<UploadOutcome, CoreError> {
        let target_path = normalize_posix_file(remote_path);
        let transfer = self.transfer().await?;

        let existing_meta = transfer.metadata(target_path.clone()).await.ok();
        let target_exists = existing_meta.is_some();
        let existing_perms = existing_meta.and_then(|m| m.permissions);

        let (parent_dir, file_name) = split_posix_parent(&target_path);
        let tmp_name = format!(".{file_name}.termpulse.{}.part", Uuid::new_v4());
        let tmp_path = join_posix_path(&parent_dir, &tmp_name);

        let mut remote_tmp = transfer
            .open_with_flags(
                tmp_path.clone(),
                OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
            )
            .await
            .map_err(|e| map_sftp_error(e, &tmp_path))?;

        let bytes = content.as_bytes();
        if let Err(err) = remote_tmp.write_all(bytes).await {
            let _ = remote_tmp.close().await;
            let _ = transfer.remove_file(tmp_path.clone()).await;
            return Err(CoreError::SftpFailed(err.to_string()));
        }
        if let Err(err) = remote_tmp.flush().await {
            let _ = remote_tmp.close().await;
            let _ = transfer.remove_file(tmp_path.clone()).await;
            return Err(CoreError::SftpFailed(err.to_string()));
        }
        remote_tmp
            .close()
            .await
            .map_err(|e| map_sftp_error(e.into(), &tmp_path))?;

        // Preserve executable / mode bits (e.g. 0755 on shell scripts)
        if let Some(perms) = existing_perms {
            let attrs = FileAttributes {
                permissions: Some(perms & 0o7777),
                ..Default::default()
            };
            let _ = transfer.set_metadata(tmp_path.clone(), attrs).await;
        }

        let atomic_replaced = if target_exists {
            match transfer
                .posix_rename(tmp_path.clone(), target_path.clone())
                .await
            {
                Ok(true) => true,
                Ok(false) => {
                    let _ = transfer.remove_file(tmp_path.clone()).await;
                    return Err(CoreError::SftpAtomicReplaceUnsupported {
                        temp_path: tmp_path,
                        target_path,
                    });
                }
                Err(err) => {
                    let _ = transfer.remove_file(tmp_path.clone()).await;
                    return Err(map_sftp_error(err, &target_path));
                }
            }
        } else {
            if let Err(err) = transfer
                .rename(tmp_path.clone(), target_path.clone())
                .await
            {
                let _ = transfer.remove_file(tmp_path.clone()).await;
                return Err(map_sftp_error(err, &target_path));
            }
            false
        };

        self.invalidate_cache(Some(&parent_dir)).await;
        Ok(UploadOutcome {
            remote_path: target_path,
            bytes_written: bytes.len() as u64,
            atomic_replaced,
        })
    }
}

#[allow(clippy::too_many_arguments)]
async fn upload_file_for_dir(
    transfer: &SftpSession,
    local_path: &Path,
    remote_path: &str,
    display_name: &str,
    fast_direct: bool,
    conflict_policy: ConflictPolicy,
    transfer_id: String,
    cancel_flag: Arc<AtomicBool>,
    progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    done_bytes: Arc<AtomicU64>,
    done_files: Arc<AtomicUsize>,
    grand_total_bytes: u64,
    files_total: usize,
) -> Result<u64, CoreError> {
    let mut local_file = tokio::fs::File::open(local_path).await?;
    let mut target_path = normalize_posix_file(remote_path);

    let (write_path, need_rename, target_exists) = if fast_direct {
        (target_path.clone(), false, false)
    } else {
        let mut exists = transfer
            .try_exists(target_path.clone())
            .await
            .map_err(|e| map_sftp_error(e, &target_path))?;
        if exists {
            match conflict_policy {
                ConflictPolicy::FailIfExists => {
                    return Err(CoreError::SftpTargetExists(target_path));
                }
                ConflictPolicy::Rename => {
                    target_path = find_available_remote_name(transfer, &target_path).await?;
                    exists = false;
                }
                ConflictPolicy::Overwrite => {}
            }
        }
        let (parent_dir, file_name) = split_posix_parent(&target_path);
        let tmp_name = format!(".{file_name}.termpulse.{}.part", Uuid::new_v4());
        (join_posix_path(&parent_dir, &tmp_name), true, exists)
    };

    let mut remote_file = transfer
        .open_with_flags(
            write_path.clone(),
            OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
        )
        .await
        .map_err(|e| map_sftp_error(e, &write_path))?;

    let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
    let mut written = 0u64;

    loop {
        if cancel_flag.load(Ordering::Acquire) {
            let _ = remote_file.close().await;
            let _ = transfer.remove_file(write_path.clone()).await;
            return Err(CoreError::TransferCancelled);
        }

        let read_n = match local_file.read(&mut buf).await {
            Ok(n) => n,
            Err(err) => {
                let _ = remote_file.close().await;
                let _ = transfer.remove_file(write_path.clone()).await;
                return Err(CoreError::Io(err));
            }
        };
        if read_n == 0 {
            break;
        }

        if let Err(err) = remote_file.write_all(&buf[..read_n]).await {
            let _ = remote_file.close().await;
            let _ = transfer.remove_file(write_path.clone()).await;
            return Err(CoreError::SftpFailed(err.to_string()));
        }

        written += read_n as u64;
        let cum_bytes = done_bytes.fetch_add(read_n as u64, Ordering::Relaxed) + read_n as u64;
        if let Some(tx) = &progress_tx {
            let _ = tx.send(TransferProgress {
                transfer_id: transfer_id.clone(),
                transferred_bytes: cum_bytes,
                total_bytes: grand_total_bytes,
                files_done: Some(done_files.load(Ordering::Relaxed)),
                files_total: Some(files_total),
                current_file: Some(display_name.to_string()),
            });
        }
    }

    if let Err(err) = remote_file.flush().await {
        let _ = remote_file.close().await;
        let _ = transfer.remove_file(write_path.clone()).await;
        return Err(CoreError::SftpFailed(err.to_string()));
    }
    remote_file
        .close()
        .await
        .map_err(|e| map_sftp_error(e.into(), &write_path))?;

    if cancel_flag.load(Ordering::Acquire) {
        let _ = transfer.remove_file(write_path.clone()).await;
        return Err(CoreError::TransferCancelled);
    }

    if need_rename {
        if target_exists {
            match transfer
                .posix_rename(write_path.clone(), target_path.clone())
                .await
            {
                Ok(true) => {}
                Ok(false) => {
                    return Err(CoreError::SftpAtomicReplaceUnsupported {
                        temp_path: write_path,
                        target_path,
                    });
                }
                Err(err) => {
                    let _ = transfer.remove_file(write_path.clone()).await;
                    return Err(map_sftp_error(err, &target_path));
                }
            }
        } else if let Err(err) = transfer
            .rename(write_path.clone(), target_path.clone())
            .await
        {
            let _ = transfer.remove_file(write_path.clone()).await;
            return Err(map_sftp_error(err, &target_path));
        }
    }

    let finished_files = done_files.fetch_add(1, Ordering::Relaxed) + 1;
    let cum_bytes = done_bytes.load(Ordering::Relaxed);
    if let Some(tx) = &progress_tx {
        let _ = tx.send(TransferProgress {
            transfer_id,
            transferred_bytes: cum_bytes,
            total_bytes: grand_total_bytes,
            files_done: Some(finished_files),
            files_total: Some(files_total),
            current_file: Some(display_name.to_string()),
        });
    }

    Ok(written)
}

#[allow(clippy::too_many_arguments)]
async fn download_file_for_dir(
    transfer: &SftpSession,
    remote_path: &str,
    local_path: &Path,
    display_name: &str,
    transfer_id: String,
    cancel_flag: Arc<AtomicBool>,
    progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    done_bytes: Arc<AtomicU64>,
    done_files: Arc<AtomicUsize>,
    grand_total_bytes: u64,
    files_total: usize,
) -> Result<u64, CoreError> {
    let normalized_remote = normalize_posix_file(remote_path);
    let mut remote_file = transfer
        .open(normalized_remote.clone())
        .await
        .map_err(|e| map_sftp_error(e, &normalized_remote))?;

    let parent = local_path.parent().unwrap_or_else(|| Path::new("."));
    tokio::fs::create_dir_all(parent).await?;
    let fname = local_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let tmp_local = parent.join(format!(".{fname}.termpulse.{}.part", Uuid::new_v4()));
    let mut local_tmp = tokio::fs::File::create(&tmp_local).await?;

    let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
    let mut written = 0u64;

    loop {
        if cancel_flag.load(Ordering::Acquire) {
            drop(local_tmp);
            let _ = remote_file.close().await;
            let _ = tokio::fs::remove_file(&tmp_local).await;
            return Err(CoreError::TransferCancelled);
        }

        let read_n = match remote_file.read(&mut buf).await {
            Ok(n) => n,
            Err(err) => {
                drop(local_tmp);
                let _ = remote_file.close().await;
                let _ = tokio::fs::remove_file(&tmp_local).await;
                return Err(CoreError::SftpFailed(err.to_string()));
            }
        };
        if read_n == 0 {
            break;
        }

        if let Err(err) = local_tmp.write_all(&buf[..read_n]).await {
            drop(local_tmp);
            let _ = remote_file.close().await;
            let _ = tokio::fs::remove_file(&tmp_local).await;
            return Err(CoreError::Io(err));
        }

        written += read_n as u64;
        let cum_bytes = done_bytes.fetch_add(read_n as u64, Ordering::Relaxed) + read_n as u64;
        if let Some(tx) = &progress_tx {
            let _ = tx.send(TransferProgress {
                transfer_id: transfer_id.clone(),
                transferred_bytes: cum_bytes,
                total_bytes: grand_total_bytes,
                files_done: Some(done_files.load(Ordering::Relaxed)),
                files_total: Some(files_total),
                current_file: Some(display_name.to_string()),
            });
        }
    }

    local_tmp.flush().await?;
    drop(local_tmp);
    let _ = remote_file.close().await;

    if cancel_flag.load(Ordering::Acquire) {
        let _ = tokio::fs::remove_file(&tmp_local).await;
        return Err(CoreError::TransferCancelled);
    }

    if local_path.exists() {
        tokio::fs::remove_file(local_path).await?;
    }
    tokio::fs::rename(&tmp_local, local_path).await?;

    let finished_files = done_files.fetch_add(1, Ordering::Relaxed) + 1;
    let cum_bytes = done_bytes.load(Ordering::Relaxed);
    if let Some(tx) = &progress_tx {
        let _ = tx.send(TransferProgress {
            transfer_id,
            transferred_bytes: cum_bytes,
            total_bytes: grand_total_bytes,
            files_done: Some(finished_files),
            files_total: Some(files_total),
            current_file: Some(display_name.to_string()),
        });
    }

    Ok(written)
}

fn map_sftp_error(err: SftpError, path: &str) -> CoreError {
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

fn normalize_posix_dir(path: &str) -> String {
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

fn normalize_posix_file(path: &str) -> String {
    let trimmed = path.trim();
    if trimmed == "/" {
        "/".to_string()
    } else {
        trimmed.trim_end_matches('/').to_string()
    }
}

fn join_posix_path(dir: &str, name: &str) -> String {
    if dir == "/" {
        format!("/{name}")
    } else {
        format!("{dir}/{name}")
    }
}

fn split_posix_parent(path: &str) -> (String, String) {
    match path.rsplit_once('/') {
        Some(("", name)) => ("/".to_string(), name.to_string()),
        Some((parent, name)) => (parent.to_string(), name.to_string()),
        None => (".".to_string(), path.to_string()),
    }
}

async fn find_available_remote_name(
    sftp: &SftpSession,
    remote_path: &str,
) -> Result<String, CoreError> {
    let (parent, name) = split_posix_parent(remote_path);
    let (stem, ext) = match name.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s.to_string(), format!(".{e}")),
        _ => (name, String::new()),
    };

    for idx in 1..=999 {
        let candidate_name = format!("{stem} ({idx}){ext}");
        let candidate = join_posix_path(&parent, &candidate_name);
        let exists = sftp
            .try_exists(candidate.clone())
            .await
            .map_err(|e| map_sftp_error(e, &candidate))?;
        if !exists {
            return Ok(candidate);
        }
    }

    Err(CoreError::SftpFailed(
        "could not find available unique filename".into(),
    ))
}
