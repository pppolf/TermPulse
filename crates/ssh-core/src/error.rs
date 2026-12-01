use serde::Serialize;
use thiserror::Error;

/// Unified sanitized application error returned across IPC boundaries.
/// Never embed raw passwords, private keys, or passphrases in error messages.
#[derive(Debug, Error)]
pub enum CoreError {
    #[error("invalid argument: {0}")]
    InvalidArgument(String),

    #[error("connection failed: {0}")]
    ConnectionFailed(String),

    #[error("connection timed out: {0}")]
    Timeout(String),

    #[error("host key rejected for {hostname}:{port} ({fingerprint_sha256})")]
    HostKeyRejected {
        hostname: String,
        port: u16,
        fingerprint_sha256: String,
    },

    #[error(
        "HOST KEY CHANGED for {hostname}:{port} ({key_type}): expected {old_fingerprint}, got {new_fingerprint}"
    )]
    HostKeyChanged {
        hostname: String,
        port: u16,
        key_type: String,
        old_fingerprint: String,
        new_fingerprint: String,
    },

    #[error("authentication failed: {0}")]
    AuthenticationFailed(String),

    #[error("private key decode failed: {0}")]
    KeyDecodeFailed(String),

    #[error("channel error: {0}")]
    ChannelFailed(String),

    #[error("session not found: {0}")]
    SessionNotFound(String),

    #[error("session already closed")]
    SessionClosed,

    #[error("SFTP unavailable on remote host: {0}")]
    SftpUnavailable(String),

    #[error("SFTP permission denied: {0}")]
    SftpPermissionDenied(String),

    #[error("SFTP path not found: {0}")]
    SftpNotFound(String),

    #[error("SFTP target already exists: {0}")]
    SftpTargetExists(String),

    #[error("SFTP server does not support atomic replace for {target_path} (temp file left at {temp_path})")]
    SftpAtomicReplaceUnsupported {
        temp_path: String,
        target_path: String,
    },

    #[error("SFTP operation failed: {0}")]
    SftpFailed(String),

    #[error("file transfer cancelled")]
    TransferCancelled,

    #[error("file transfer paused")]
    TransferPaused,

    #[error("database error: {0}")]
    Database(String),

    #[error("secret store error: {0}")]
    SecretStore(String),

    #[error("encrypted vault is locked; please unlock with your master passphrase")]
    VaultLocked,

    #[error("crypto error: {0}")]
    Crypto(String),

    #[error("config import error: {0}")]
    ConfigImport(String),

    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ErrorPayload {
    pub code: &'static str,
    pub message: String,
}

impl From<&CoreError> for ErrorPayload {
    fn from(err: &CoreError) -> Self {
        let code = match err {
            CoreError::InvalidArgument(_) => "INVALID_ARGUMENT",
            CoreError::ConnectionFailed(_) => "CONNECTION_FAILED",
            CoreError::Timeout(_) => "TIMEOUT",
            CoreError::HostKeyRejected { .. } => "HOST_KEY_REJECTED",
            CoreError::HostKeyChanged { .. } => "HOST_KEY_CHANGED",
            CoreError::AuthenticationFailed(_) => "AUTH_FAILED",
            CoreError::KeyDecodeFailed(_) => "KEY_DECODE_FAILED",
            CoreError::ChannelFailed(_) => "CHANNEL_FAILED",
            CoreError::SessionNotFound(_) => "SESSION_NOT_FOUND",
            CoreError::SessionClosed => "SESSION_CLOSED",
            CoreError::SftpUnavailable(_) => "SFTP_UNAVAILABLE",
            CoreError::SftpPermissionDenied(_) => "SFTP_PERMISSION_DENIED",
            CoreError::SftpNotFound(_) => "SFTP_NOT_FOUND",
            CoreError::SftpTargetExists(_) => "SFTP_TARGET_EXISTS",
            CoreError::SftpAtomicReplaceUnsupported { .. } => "SFTP_ATOMIC_REPLACE_UNSUPPORTED",
            CoreError::SftpFailed(_) => "SFTP_FAILED",
            CoreError::TransferCancelled => "TRANSFER_CANCELLED",
            CoreError::TransferPaused => "TRANSFER_PAUSED",
            CoreError::Database(_) => "DATABASE_ERROR",
            CoreError::SecretStore(_) => "SECRET_STORE_ERROR",
            CoreError::VaultLocked => "VAULT_LOCKED",
            CoreError::Crypto(_) => "CRYPTO_ERROR",
            CoreError::ConfigImport(_) => "CONFIG_IMPORT_ERROR",
            CoreError::Io(_) => "IO_ERROR",
        };
        Self {
            code,
            message: err.to_string(),
        }
    }
}
