pub mod backpressure;
pub mod host_key;
pub mod session;

pub use backpressure::{BackpressureConfig, FlowController};
pub use host_key::{
    HostKeyChallenge, HostKeyDecision, HostKeyPrompter, HostKeyRecord, HostKeyStatus,
    KnownHostsStore, MemoryKnownHostsStore,
};
pub use session::{
    AuthMethod, ConnectConfig, JumpHopConfig, SessionEvent, SessionState, SshSession,
};

use crate::error::CoreError;

/// Decodes a PEM/OpenSSH/PPK private key and returns its public key SHA256 fingerprint.
pub fn decode_private_key_fingerprint(
    pem: &str,
    passphrase: Option<&str>,
) -> Result<String, CoreError> {
    let key = russh::keys::decode_secret_key(pem, passphrase)
        .map_err(|e| CoreError::KeyDecodeFailed(e.to_string()))?;
    Ok(key
        .public_key()
        .fingerprint(russh::keys::HashAlg::Sha256)
        .to_string())
}
