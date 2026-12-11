use std::io::SeekFrom;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{FileType, OpenFlags};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::{mpsc, Semaphore};
use tokio::task::JoinSet;
use uuid::Uuid;

use crate::error::CoreError;

use super::{
    join_posix_path, map_sftp_error, normalize_posix_dir, normalize_posix_file, safe_local_child,
    sanitize_local_filename, split_posix_parent, ConflictPolicy, DownloadOutcome, DualSftpClient,
    TransferProgress, TransferSignal, UploadOutcome, DIR_TRANSFER_CONCURRENCY, STREAM_CHUNK_BYTES,
};

const MAX_RECURSIVE_DIR_DEPTH: usize = 64;
const MAX_RECURSIVE_DIR_ENTRIES: usize = 100_000;

/// Computes a deterministic sibling `.part` filename anchored to the source file's
/// `(direction, local_path, remote_path, total_bytes, source_mtime_secs)` fingerprint.
/// Changing file size or mtime produces a different filename so stale partial data is
/// never silently appended to a modified source file.
pub(crate) fn resumable_part_filename(
    file_name: &str,
    direction: &str,
    local_path: &Path,
    remote_path: &str,
    total_bytes: u64,
    source_mtime_secs: u64,
) -> String {
    const FNV_OFFSET: u128 = 0x6c62272e07bb014262b821756295c58d;
    const FNV_PRIME: u128 = 0x0000000001000000000000000000013b;
    let mut hash = FNV_OFFSET;
    let feed = |h: &mut u128, bytes: &[u8]| {
        for &b in bytes {
            *h ^= u128::from(b);
            *h = h.wrapping_mul(FNV_PRIME);
        }
        *h ^= 0xff;
        *h = h.wrapping_mul(FNV_PRIME);
    };
    feed(&mut hash, direction.as_bytes());
    feed(&mut hash, local_path.to_string_lossy().as_bytes());
    feed(&mut hash, remote_path.as_bytes());
    feed(&mut hash, &total_bytes.to_le_bytes());
    feed(&mut hash, &source_mtime_secs.to_le_bytes());
    let folded = (hash as u64) ^ ((hash >> 64) as u64);
    format!(".{file_name}.termpulse.r-{folded:016x}.part")
}

pub(crate) fn is_resumable_part_for(entry_name: &str, file_name: &str) -> bool {
    let prefix = format!(".{file_name}.termpulse.r-");
    entry_name.starts_with(&prefix) && entry_name.ends_with(".part")
}

/// Deletes any local resumable `.part` sibling files created for `local_path`.
pub async fn cleanup_partial_download(local_path: &Path) -> Result<usize, CoreError> {
    let Some(parent) = local_path.parent() else {
        return Ok(0);
    };
    let Some(raw_fname) = local_path.file_name().and_then(|s| s.to_str()) else {
        return Ok(0);
    };
    let fname = sanitize_local_filename(raw_fname);
    let mut removed = 0usize;
    let Ok(mut dir) = tokio::fs::read_dir(parent).await else {
        return Ok(0);
    };
    while let Ok(Some(entry)) = dir.next_entry().await {
        let name = entry.file_name().to_string_lossy().to_string();
        if is_resumable_part_for(&name, &fname) && tokio::fs::remove_file(entry.path()).await.is_ok()
        {
            removed += 1;
        }
    }
    Ok(removed)
}

impl DualSftpClient {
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
                resumed_from_bytes: None,
                files_done: Some(0),
                files_total: Some(files_total),
                current_file: Some("Preparing remote directories…".into()),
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
            resumed_from_bytes: None,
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
        self.upload_file_inner(
            local_path,
            remote_path,
            conflict_policy,
            transfer_id,
            None,
            Some(cancel_flag),
            false,
            progress_tx,
        )
        .await
    }

    /// Resumable single-file upload over `SFTP-Transfer`.
    /// When `resume` is enabled, uses a deterministic `.part` filename tied to the local file's
    /// size and mtime; pausing or dropping mid-transfer preserves the `.part` file so a retry
    /// seeks and continues from the exact written offset, while explicit cancellation deletes it.
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_file_resumable(
        &self,
        local_path: &Path,
        remote_path: &str,
        conflict_policy: ConflictPolicy,
        transfer_id: String,
        signal: Arc<TransferSignal>,
        resume: bool,
        progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    ) -> Result<UploadOutcome, CoreError> {
        self.upload_file_inner(
            local_path,
            remote_path,
            conflict_policy,
            transfer_id,
            Some(signal),
            None,
            resume,
            progress_tx,
        )
        .await
    }

    /// Deletes any remote resumable `.part` sibling files created for `remote_path`.
    pub async fn cleanup_partial_upload(&self, remote_path: &str) -> Result<usize, CoreError> {
        let target_path = normalize_posix_file(remote_path);
        let (parent_dir, file_name) = split_posix_parent(&target_path);
        let transfer = self.transfer().await?;
        let Ok(entries) = transfer.read_dir(parent_dir.clone()).await else {
            return Ok(0);
        };
        let mut removed = 0usize;
        for entry in entries {
            let name = entry.file_name().to_string();
            if is_resumable_part_for(&name, &file_name) {
                let path = join_posix_path(&parent_dir, &name);
                if transfer.remove_file(path).await.is_ok() {
                    removed += 1;
                }
            }
        }
        if removed > 0 {
            self.invalidate_cache(Some(&parent_dir)).await;
        }
        Ok(removed)
    }

    #[allow(clippy::too_many_arguments)]
    async fn upload_file_inner(
        &self,
        local_path: &Path,
        remote_path: &str,
        conflict_policy: ConflictPolicy,
        transfer_id: String,
        signal: Option<Arc<TransferSignal>>,
        legacy_cancel: Option<Arc<AtomicBool>>,
        resume: bool,
        progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    ) -> Result<UploadOutcome, CoreError> {
        let is_cancelled = || {
            signal.as_ref().is_some_and(|s| s.is_cancelled())
                || legacy_cancel
                    .as_ref()
                    .is_some_and(|f| f.load(Ordering::Acquire))
        };
        let is_paused = || signal.as_ref().is_some_and(|s| s.is_paused());

        let mut local_file = tokio::fs::File::open(local_path).await?;
        let local_meta = local_file.metadata().await?;
        let total_bytes = local_meta.len();
        let source_mtime_secs = local_meta
            .modified()
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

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
        let tmp_name = if resume {
            resumable_part_filename(
                &file_name,
                "upload",
                local_path,
                &target_path,
                total_bytes,
                source_mtime_secs,
            )
        } else {
            format!(".{file_name}.termpulse.{}.part", Uuid::new_v4())
        };
        let tmp_path = join_posix_path(&parent_dir, &tmp_name);

        let existing_part_size = if resume {
            transfer
                .metadata(tmp_path.clone())
                .await
                .ok()
                .and_then(|m| m.size)
                .unwrap_or(0)
        } else {
            0
        };

        let mut written = 0u64;
        let mut resumed_from: Option<u64> = None;

        if resume && total_bytes > 0 && existing_part_size == total_bytes {
            // Partial file already holds the complete payload; jump directly to atomic finalize.
            written = total_bytes;
            resumed_from = Some(total_bytes);
            if let Some(tx) = &progress_tx {
                let _ = tx.send(TransferProgress {
                    transfer_id: transfer_id.clone(),
                    transferred_bytes: written,
                    total_bytes,
                    resumed_from_bytes: resumed_from,
                    files_done: None,
                    files_total: None,
                    current_file: None,
                });
            }
        } else {
            let mut remote_tmp = if resume && existing_part_size > 0 && existing_part_size < total_bytes {
                let mut f = transfer
                    .open_with_flags(tmp_path.clone(), OpenFlags::WRITE)
                    .await
                    .map_err(|e| map_sftp_error(e, &tmp_path))?;
                f.seek(SeekFrom::Start(existing_part_size))
                    .await
                    .map_err(|e| CoreError::SftpFailed(format!("seek remote partial failed: {e}")))?;
                local_file.seek(SeekFrom::Start(existing_part_size)).await?;
                written = existing_part_size;
                resumed_from = Some(existing_part_size);
                if let Some(tx) = &progress_tx {
                    let _ = tx.send(TransferProgress {
                        transfer_id: transfer_id.clone(),
                        transferred_bytes: written,
                        total_bytes,
                        resumed_from_bytes: resumed_from,
                        files_done: None,
                        files_total: None,
                        current_file: None,
                    });
                }
                f
            } else {
                transfer
                    .open_with_flags(
                        tmp_path.clone(),
                        OpenFlags::CREATE | OpenFlags::TRUNCATE | OpenFlags::WRITE,
                    )
                    .await
                    .map_err(|e| map_sftp_error(e, &tmp_path))?
            };

            let mut buf = vec![0u8; STREAM_CHUNK_BYTES];

            loop {
                if is_cancelled() {
                    let _ = remote_tmp.close().await;
                    let _ = transfer.remove_file(tmp_path.clone()).await;
                    return Err(CoreError::TransferCancelled);
                }
                if is_paused() {
                    let _ = remote_tmp.flush().await;
                    let _ = remote_tmp.close().await;
                    return Err(CoreError::TransferPaused);
                }

                let read_n = match local_file.read(&mut buf).await {
                    Ok(n) => n,
                    Err(err) => {
                        let _ = remote_tmp.flush().await;
                        let _ = remote_tmp.close().await;
                        if !resume || written == 0 {
                            let _ = transfer.remove_file(tmp_path.clone()).await;
                        }
                        return Err(CoreError::Io(err));
                    }
                };
                if read_n == 0 {
                    break;
                }

                if let Err(err) = remote_tmp.write_all(&buf[..read_n]).await {
                    let _ = remote_tmp.close().await;
                    if !resume || written == 0 {
                        let _ = transfer.remove_file(tmp_path.clone()).await;
                    }
                    return Err(CoreError::SftpFailed(err.to_string()));
                }

                written += read_n as u64;
                if let Some(tx) = &progress_tx {
                    let _ = tx.send(TransferProgress {
                        transfer_id: transfer_id.clone(),
                        transferred_bytes: written,
                        total_bytes,
                        resumed_from_bytes: resumed_from,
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
                if !resume || written == 0 {
                    let _ = transfer.remove_file(tmp_path.clone()).await;
                }
                return Err(CoreError::SftpFailed(err.to_string()));
            }
            remote_tmp
                .close()
                .await
                .map_err(|e| map_sftp_error(e.into(), &tmp_path))?;
        }

        if is_cancelled() {
            let _ = transfer.remove_file(tmp_path.clone()).await;
            return Err(CoreError::TransferCancelled);
        }
        if is_paused() {
            return Err(CoreError::TransferPaused);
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
            resumed_from_bytes: resumed_from,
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
        self.download_file_inner(
            remote_path,
            local_path,
            transfer_id,
            None,
            Some(cancel_flag),
            false,
            progress_tx,
        )
        .await
    }

    /// Resumable single-file download over `SFTP-Transfer`.
    /// When `resume` is enabled, uses a deterministic local `.part` file tied to the remote
    /// file's size and mtime so paused or interrupted transfers continue from the saved offset.
    #[allow(clippy::too_many_arguments)]
    pub async fn download_file_resumable(
        &self,
        remote_path: &str,
        local_path: &Path,
        transfer_id: String,
        signal: Arc<TransferSignal>,
        resume: bool,
        progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    ) -> Result<DownloadOutcome, CoreError> {
        self.download_file_inner(
            remote_path,
            local_path,
            transfer_id,
            Some(signal),
            None,
            resume,
            progress_tx,
        )
        .await
    }

    #[allow(clippy::too_many_arguments)]
    async fn download_file_inner(
        &self,
        remote_path: &str,
        local_path: &Path,
        transfer_id: String,
        signal: Option<Arc<TransferSignal>>,
        legacy_cancel: Option<Arc<AtomicBool>>,
        resume: bool,
        progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    ) -> Result<DownloadOutcome, CoreError> {
        let is_cancelled = || {
            signal.as_ref().is_some_and(|s| s.is_cancelled())
                || legacy_cancel
                    .as_ref()
                    .is_some_and(|f| f.load(Ordering::Acquire))
        };
        let is_paused = || signal.as_ref().is_some_and(|s| s.is_paused());

        let transfer = self.transfer().await?;
        let normalized_remote = normalize_posix_file(remote_path);
        let meta = transfer
            .metadata(normalized_remote.clone())
            .await
            .map_err(|e| map_sftp_error(e, &normalized_remote))?;
        let total_bytes = meta.size.unwrap_or(0);
        let remote_mtime_secs = u64::from(meta.mtime.unwrap_or(0));

        let parent = local_path.parent().unwrap_or_else(|| Path::new("."));
        tokio::fs::create_dir_all(parent).await?;
        let raw_fname = local_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("download");
        let fname = sanitize_local_filename(raw_fname);
        let tmp_local = if resume {
            parent.join(resumable_part_filename(
                &fname,
                "download",
                local_path,
                &normalized_remote,
                total_bytes,
                remote_mtime_secs,
            ))
        } else {
            parent.join(format!(".{fname}.termpulse.{}.part", Uuid::new_v4()))
        };

        let existing_part_size = if resume {
            tokio::fs::metadata(&tmp_local)
                .await
                .map(|m| m.len())
                .unwrap_or(0)
        } else {
            0
        };

        let mut written = 0u64;
        let mut resumed_from: Option<u64> = None;

        if resume && total_bytes > 0 && existing_part_size == total_bytes {
            written = total_bytes;
            resumed_from = Some(total_bytes);
            if let Some(tx) = &progress_tx {
                let _ = tx.send(TransferProgress {
                    transfer_id: transfer_id.clone(),
                    transferred_bytes: written,
                    total_bytes,
                    resumed_from_bytes: resumed_from,
                    files_done: None,
                    files_total: None,
                    current_file: None,
                });
            }
        } else {
            let mut remote_file = transfer
                .open(normalized_remote.clone())
                .await
                .map_err(|e| map_sftp_error(e, &normalized_remote))?;

            let mut local_tmp = if resume && existing_part_size > 0 && existing_part_size < total_bytes {
                remote_file
                    .seek(SeekFrom::Start(existing_part_size))
                    .await
                    .map_err(|e| CoreError::SftpFailed(format!("seek remote file failed: {e}")))?;
                let mut f = tokio::fs::OpenOptions::new()
                    .write(true)
                    .open(&tmp_local)
                    .await?;
                f.seek(SeekFrom::Start(existing_part_size)).await?;
                written = existing_part_size;
                resumed_from = Some(existing_part_size);
                if let Some(tx) = &progress_tx {
                    let _ = tx.send(TransferProgress {
                        transfer_id: transfer_id.clone(),
                        transferred_bytes: written,
                        total_bytes,
                        resumed_from_bytes: resumed_from,
                        files_done: None,
                        files_total: None,
                        current_file: None,
                    });
                }
                f
            } else {
                tokio::fs::File::create(&tmp_local).await?
            };

            let mut buf = vec![0u8; STREAM_CHUNK_BYTES];

            loop {
                if is_cancelled() {
                    drop(local_tmp);
                    let _ = remote_file.close().await;
                    let _ = tokio::fs::remove_file(&tmp_local).await;
                    return Err(CoreError::TransferCancelled);
                }
                if is_paused() {
                    let _ = local_tmp.flush().await;
                    drop(local_tmp);
                    let _ = remote_file.close().await;
                    return Err(CoreError::TransferPaused);
                }

                let read_n = match remote_file.read(&mut buf).await {
                    Ok(n) => n,
                    Err(err) => {
                        let _ = local_tmp.flush().await;
                        drop(local_tmp);
                        let _ = remote_file.close().await;
                        if !resume || written == 0 {
                            let _ = tokio::fs::remove_file(&tmp_local).await;
                        }
                        return Err(CoreError::SftpFailed(err.to_string()));
                    }
                };
                if read_n == 0 {
                    break;
                }

                if let Err(err) = local_tmp.write_all(&buf[..read_n]).await {
                    drop(local_tmp);
                    let _ = remote_file.close().await;
                    if !resume || written == 0 {
                        let _ = tokio::fs::remove_file(&tmp_local).await;
                    }
                    return Err(CoreError::Io(err));
                }

                written += read_n as u64;
                if let Some(tx) = &progress_tx {
                    let _ = tx.send(TransferProgress {
                        transfer_id: transfer_id.clone(),
                        transferred_bytes: written,
                        total_bytes,
                        resumed_from_bytes: resumed_from,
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
        }

        if is_cancelled() {
            let _ = tokio::fs::remove_file(&tmp_local).await;
            return Err(CoreError::TransferCancelled);
        }
        if is_paused() {
            return Err(CoreError::TransferPaused);
        }

        // On Windows `tokio::fs::rename` can fail if target exists; replace cleanly.
        if local_path.exists() {
            tokio::fs::remove_file(local_path).await?;
        }
        tokio::fs::rename(&tmp_local, local_path).await?;

        Ok(DownloadOutcome {
            local_path: local_path.to_string_lossy().to_string(),
            bytes_written: written,
            resumed_from_bytes: resumed_from,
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
        let root_canon = local_dir.canonicalize()?;

        let transfer = self.transfer().await?;
        let mut scan_queue = std::collections::VecDeque::new();
        scan_queue.push_back((root_remote, root_canon.clone(), String::new(), 0usize));
        let mut files: Vec<(String, PathBuf, String, u64)> = Vec::new();
        let mut grand_total_bytes = 0u64;
        let mut total_entries = 0usize;

        while let Some((cur_remote, cur_local, rel_prefix, depth)) = scan_queue.pop_front() {
            if cancel_flag.load(Ordering::Acquire) {
                return Err(CoreError::TransferCancelled);
            }
            if depth > MAX_RECURSIVE_DIR_DEPTH {
                return Err(CoreError::InvalidArgument(format!(
                    "recursive download exceeded maximum directory depth ({MAX_RECURSIVE_DIR_DEPTH})"
                )));
            }
            let entries = transfer
                .read_dir(cur_remote.clone())
                .await
                .map_err(|e| map_sftp_error(e, &cur_remote))?;

            for entry in entries {
                if cancel_flag.load(Ordering::Acquire) {
                    return Err(CoreError::TransferCancelled);
                }
                total_entries += 1;
                if total_entries > MAX_RECURSIVE_DIR_ENTRIES {
                    return Err(CoreError::InvalidArgument(format!(
                        "recursive download exceeded maximum entry limit ({MAX_RECURSIVE_DIR_ENTRIES})"
                    )));
                }
                let name = entry.file_name().to_string();
                let child_local = match safe_local_child(&cur_local, &root_canon, &name) {
                    Ok(path) => path,
                    Err(err) => {
                        tracing::warn!(
                            remote_dir = %cur_remote,
                            raw_name = ?name,
                            "blocked unsafe SFTP recursive download path: {err}"
                        );
                        return Err(err);
                    }
                };
                let child_remote = join_posix_path(&cur_remote, &name);
                let display_name = if rel_prefix.is_empty() {
                    name.clone()
                } else {
                    format!("{rel_prefix}/{name}")
                };

                match entry.file_type() {
                    FileType::Dir => {
                        if depth + 1 > MAX_RECURSIVE_DIR_DEPTH {
                            return Err(CoreError::InvalidArgument(format!(
                                "recursive download exceeded maximum directory depth ({MAX_RECURSIVE_DIR_DEPTH})"
                            )));
                        }
                        tokio::fs::create_dir_all(&child_local).await?;
                        let canon_child = child_local.canonicalize()?;
                        if !canon_child.starts_with(&root_canon) {
                            return Err(CoreError::InvalidArgument(
                                "local download path escape blocked".into(),
                            ));
                        }
                        scan_queue.push_back((child_remote, canon_child, display_name, depth + 1));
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
                resumed_from_bytes: None,
                files_done: Some(0),
                files_total: Some(files_total),
                current_file: Some("Preparing download…".into()),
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
            resumed_from_bytes: None,
        })
    }

    /// Streams an already-opened async file handle (e.g. Android SAF `content://` or iOS
    /// security-scoped Document Picker descriptor) to `remote_path` in 64KB chunks via a
    /// remote `.part` temporary file and atomic `posix-rename` replacement (AC-07 safe).
    #[allow(clippy::too_many_arguments)]
    pub async fn upload_stream(
        &self,
        mut reader: tokio::fs::File,
        total_bytes: u64,
        remote_path: &str,
        conflict_policy: ConflictPolicy,
        transfer_id: String,
        signal: Arc<TransferSignal>,
        progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    ) -> Result<UploadOutcome, CoreError> {
        let mut target_path = normalize_posix_file(remote_path);
        let transfer = self.transfer().await?;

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
            if signal.is_cancelled() || signal.is_paused() {
                let _ = remote_tmp.close().await;
                let _ = transfer.remove_file(tmp_path.clone()).await;
                return Err(CoreError::TransferCancelled);
            }

            let read_n = match reader.read(&mut buf).await {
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
                    total_bytes: total_bytes.max(written),
                    resumed_from_bytes: None,
                    files_done: None,
                    files_total: None,
                    current_file: None,
                });
            }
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

        if signal.is_cancelled() || signal.is_paused() {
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
            resumed_from_bytes: None,
        })
    }

    /// Streams `remote_path` into an already-opened writable async file descriptor
    /// (e.g. Android SAF `content://` or iOS Document Picker destination) in 64KB chunks.
    #[allow(clippy::too_many_arguments)]
    pub async fn download_stream(
        &self,
        remote_path: &str,
        mut writer: tokio::fs::File,
        display_target: String,
        transfer_id: String,
        signal: Arc<TransferSignal>,
        progress_tx: Option<mpsc::UnboundedSender<TransferProgress>>,
    ) -> Result<DownloadOutcome, CoreError> {
        let remote_norm = normalize_posix_file(remote_path);
        let transfer = self.transfer().await?;

        let meta = transfer
            .metadata(remote_norm.clone())
            .await
            .map_err(|e| map_sftp_error(e, &remote_norm))?;
        let total_bytes = meta.size.unwrap_or(0);

        let mut remote_file = transfer
            .open_with_flags(remote_norm.clone(), OpenFlags::READ)
            .await
            .map_err(|e| map_sftp_error(e, &remote_norm))?;

        let mut buf = vec![0u8; STREAM_CHUNK_BYTES];
        let mut written = 0u64;

        loop {
            if signal.is_cancelled() || signal.is_paused() {
                let _ = remote_file.close().await;
                return Err(CoreError::TransferCancelled);
            }

            let read_n = match remote_file.read(&mut buf).await {
                Ok(n) => n,
                Err(err) => {
                    let _ = remote_file.close().await;
                    return Err(CoreError::SftpFailed(err.to_string()));
                }
            };
            if read_n == 0 {
                break;
            }

            if let Err(err) = writer.write_all(&buf[..read_n]).await {
                let _ = remote_file.close().await;
                return Err(CoreError::Io(err));
            }

            written += read_n as u64;
            if let Some(tx) = &progress_tx {
                let _ = tx.send(TransferProgress {
                    transfer_id: transfer_id.clone(),
                    transferred_bytes: written,
                    total_bytes: total_bytes.max(written),
                    resumed_from_bytes: None,
                    files_done: None,
                    files_total: None,
                    current_file: None,
                });
            }
            tokio::task::yield_now().await;
        }

        let _ = remote_file.close().await;
        writer.flush().await?;
        let _ = writer.sync_all().await;

        Ok(DownloadOutcome {
            local_path: display_target,
            bytes_written: written,
            resumed_from_bytes: None,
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
                resumed_from_bytes: None,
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
            resumed_from_bytes: None,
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
    if let Ok(meta) = tokio::fs::symlink_metadata(local_path).await {
        if meta.file_type().is_symlink() {
            return Err(CoreError::InvalidArgument(
                "refusing to overwrite local symlink during recursive download".into(),
            ));
        }
    }
    let raw_fname = local_path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("download");
    let fname = sanitize_local_filename(raw_fname);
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
                resumed_from_bytes: None,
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
            resumed_from_bytes: None,
            files_done: Some(finished_files),
            files_total: Some(files_total),
            current_file: Some(display_name.to_string()),
        });
    }

    Ok(written)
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resumable_part_filename_is_deterministic_and_sensitive_to_fingerprint() {
        let local = Path::new("/tmp/archive.tar.gz");
        let a = resumable_part_filename("archive.tar.gz", "upload", local, "/srv/archive.tar.gz", 1024, 1700000000);
        let b = resumable_part_filename("archive.tar.gz", "upload", local, "/srv/archive.tar.gz", 1024, 1700000000);
        let diff_size = resumable_part_filename("archive.tar.gz", "upload", local, "/srv/archive.tar.gz", 2048, 1700000000);
        let diff_mtime = resumable_part_filename("archive.tar.gz", "upload", local, "/srv/archive.tar.gz", 1024, 1700000001);
        let diff_dir = resumable_part_filename("archive.tar.gz", "download", local, "/srv/archive.tar.gz", 1024, 1700000000);

        assert_eq!(a, b);
        assert!(is_resumable_part_for(&a, "archive.tar.gz"));
        assert!(!is_resumable_part_for(&a, "other.tar.gz"));
        assert_ne!(a, diff_size);
        assert_ne!(a, diff_mtime);
        assert_ne!(a, diff_dir);
    }

    #[test]
    fn transfer_signal_cancel_dominates_pause() {
        let sig = TransferSignal::new();
        assert!(!sig.is_paused());
        assert!(!sig.is_cancelled());

        sig.request_pause();
        assert!(sig.is_paused());
        assert!(!sig.is_cancelled());

        sig.request_cancel();
        assert!(sig.is_cancelled());
        assert!(!sig.is_paused());

        // Subsequent pause must never downgrade cancel back to pause
        sig.request_pause();
        assert!(sig.is_cancelled());
        assert!(!sig.is_paused());
    }

    #[tokio::test]
    async fn cleanup_partial_download_removes_only_matching_resumable_parts() {
        let dir = std::env::temp_dir().join(format!("termpulse-resume-clean-{}", Uuid::new_v4()));
        tokio::fs::create_dir_all(&dir).await.unwrap();
        let target = dir.join("backup.zip");
        let part = dir.join(resumable_part_filename(
            "backup.zip",
            "download",
            &target,
            "/srv/backup.zip",
            4096,
            12345,
        ));
        let unrelated = dir.join(".other.zip.termpulse.r-0000000000000001.part");
        tokio::fs::write(&part, b"partial-bytes").await.unwrap();
        tokio::fs::write(&unrelated, b"keep-me").await.unwrap();

        let removed = cleanup_partial_download(&target).await.unwrap();
        assert_eq!(removed, 1);
        assert!(!part.exists());
        assert!(unrelated.exists());

        let _ = tokio::fs::remove_dir_all(&dir).await;
    }
}
