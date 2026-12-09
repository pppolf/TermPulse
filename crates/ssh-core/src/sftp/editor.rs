use russh_sftp::protocol::{FileAttributes, FileType, OpenFlags};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use uuid::Uuid;

use crate::error::CoreError;

use super::{
    join_posix_path, map_sftp_error, normalize_posix_file, split_posix_parent, DualSftpClient,
    RemoteTextFile, UploadOutcome,
};

impl DualSftpClient {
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
                "File is too large ({} KB). The inline editor limit is {} KB; download it locally to edit.",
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
                    "File exceeds the inline editor size limit ({} KB).",
                    max_bytes / 1024
                )));
            }
            raw.extend_from_slice(&chunk[..n]);
        }
        let _ = file.close().await;

        if raw.contains(&0u8) {
            return Err(CoreError::InvalidArgument(
                "Binary file detected (contains NUL bytes); use Download instead.".into(),
            ));
        }

        let content = String::from_utf8(raw).map_err(|_| {
            CoreError::InvalidArgument(
                "File is not valid UTF-8 text and cannot be edited inline.".into(),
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
            resumed_from_bytes: None,
        })
    }
}
