use std::io::{Read, Write};
use std::path::PathBuf;

use ssh_core::error::CoreError;
use tauri::{AppHandle, Runtime, Url};
use tauri_plugin_fs::{FilePath, FsExt, OpenOptions};

/// Returns `true` when `raw` is a platform URI such as an Android SAF `content://` URI
/// or an iOS security-scoped `file://` URL returned by native document pickers.
pub fn is_uri_path(raw: &str) -> bool {
    raw.starts_with("content://") || raw.starts_with("file://")
}

fn to_file_path(raw: &str) -> Result<FilePath, CoreError> {
    if is_uri_path(raw) {
        let url = Url::parse(raw)
            .map_err(|e| CoreError::InvalidArgument(format!("invalid file URI: {e}")))?;
        Ok(FilePath::Url(url))
    } else {
        Ok(FilePath::Path(PathBuf::from(raw)))
    }
}

/// Opens a readable `std::fs::File` for a mobile `content://` / `file://` URI via
/// `tauri-plugin-fs` (Android ContentResolver / iOS security-scoped URL).
pub fn open_uri_read<R: Runtime>(
    app: &AppHandle<R>,
    uri: &str,
) -> Result<(std::fs::File, u64), CoreError> {
    let fp = to_file_path(uri)?;
    let mut opts = OpenOptions::new();
    opts.read(true);
    let file = app
        .fs()
        .open(fp, opts)
        .map_err(|e| CoreError::InvalidArgument(format!("failed to open URI for reading: {e}")))?;
    let total_bytes = file.metadata().map(|m| m.len()).unwrap_or(0);
    Ok((file, total_bytes))
}

/// Opens a writable/truncated `std::fs::File` for a mobile `content://` / `file://` URI
/// via `tauri-plugin-fs`.
pub fn open_uri_write<R: Runtime>(
    app: &AppHandle<R>,
    uri: &str,
) -> Result<std::fs::File, CoreError> {
    let fp = to_file_path(uri)?;
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true);
    app.fs()
        .open(fp, opts)
        .map_err(|e| CoreError::InvalidArgument(format!("failed to open URI for writing: {e}")))
}

/// Reads a UTF-8 text file from either a regular filesystem path or a mobile `content://`/`file://`
/// URI while enforcing an upper byte limit.
pub fn read_text_limited<R: Runtime>(
    app: &AppHandle<R>,
    raw_path: &str,
    max_bytes: u64,
) -> Result<String, CoreError> {
    if is_uri_path(raw_path) {
        let (file, reported_len) = open_uri_read(app, raw_path)?;
        if reported_len > max_bytes {
            return Err(CoreError::InvalidArgument(format!(
                "file exceeds {} KB limit",
                max_bytes / 1024
            )));
        }
        let mut buf = Vec::new();
        file.take(max_bytes + 1).read_to_end(&mut buf)?;
        if buf.len() as u64 > max_bytes {
            return Err(CoreError::InvalidArgument(format!(
                "file exceeds {} KB limit",
                max_bytes / 1024
            )));
        }
        return String::from_utf8(buf)
            .map_err(|_| CoreError::InvalidArgument("file is not valid UTF-8 text".into()));
    }

    let path = PathBuf::from(raw_path);
    let meta = std::fs::metadata(&path)?;
    if meta.len() > max_bytes {
        return Err(CoreError::InvalidArgument(format!(
            "file exceeds {} KB limit",
            max_bytes / 1024
        )));
    }
    Ok(std::fs::read_to_string(&path)?)
}

/// Writes UTF-8 bytes to either a regular filesystem path or a mobile `content://`/`file://` URI.
pub fn write_bytes<R: Runtime>(
    app: &AppHandle<R>,
    raw_path: &str,
    bytes: &[u8],
) -> Result<(), CoreError> {
    if is_uri_path(raw_path) {
        let mut file = open_uri_write(app, raw_path)?;
        file.write_all(bytes)?;
        file.flush()?;
        let _ = file.sync_all();
        return Ok(());
    }
    std::fs::write(raw_path, bytes)?;
    Ok(())
}
