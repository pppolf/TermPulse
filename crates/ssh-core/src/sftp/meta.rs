use std::time::{Duration, Instant};

use russh_sftp::client::SftpSession;
use russh_sftp::protocol::{FileAttributes, FileType};

use crate::error::CoreError;

use super::{
    is_safe_remote_entry_name, join_posix_path, map_sftp_error, normalize_posix_dir,
    normalize_posix_file, split_posix_parent, CachedDir, DualSftpClient, ListDirResult, SftpEntry,
    SftpEntryKind, DEFAULT_META_TIMEOUT_SECS,
};

impl DualSftpClient {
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
            if !is_safe_remote_entry_name(&name) {
                tracing::warn!(
                    dir = %normalized,
                    raw_name = ?name,
                    "skipping unsafe SFTP directory entry name"
                );
                continue;
            }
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
                link_target: None,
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

        // Resolve whether symlinks point to directories and their target path for modest directory sizes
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
                    if let Ok(Ok(target)) = tokio::time::timeout(
                        Duration::from_millis(400),
                        meta.read_link(item.full_path.clone()),
                    )
                    .await
                    {
                        let trimmed = target.trim();
                        if !trimmed.is_empty() {
                            item.link_target = Some(trimmed.to_string());
                        }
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

    /// Updates POSIX permission bits (e.g. `0o644`, `0o755`) on a remote file or directory.
    pub async fn chmod_path(&self, path: &str, mode: u32) -> Result<(), CoreError> {
        if mode > 0o7777 {
            return Err(CoreError::InvalidArgument(format!(
                "invalid POSIX permission mode: {mode:#o}"
            )));
        }
        let target = normalize_posix_file(path);
        let meta = self.meta().await?;
        let attrs = FileAttributes {
            permissions: Some(mode & 0o7777),
            ..Default::default()
        };
        meta.set_metadata(target.clone(), attrs)
            .await
            .map_err(|e| map_sftp_error(e, &target))?;
        let (parent, _) = split_posix_parent(&target);
        self.invalidate_cache(Some(&parent)).await;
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
}
