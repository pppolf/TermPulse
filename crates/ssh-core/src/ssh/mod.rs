pub mod backpressure;
pub mod forward;
pub mod host_key;
pub mod proxy;
pub mod session;
pub mod tmux;

pub use backpressure::{BackpressureConfig, FlowController};
pub use forward::{
    ActivePortForwardInfo, PortForwardKind, PortForwardManager, RemoteForwardRegistry,
    StartPortForwardSpec,
};
pub use host_key::{
    HostKeyChallenge, HostKeyDecision, HostKeyPrompter, HostKeyRecord, HostKeyStatus,
    KnownHostsStore, MemoryKnownHostsStore,
};
pub use proxy::{connect_via_proxy, ProxyConfig, ProxyKind, ResolvedProxy};
pub use session::{
    AuthMethod, AuthPrompter, ConnectConfig, JumpHopConfig, KeyboardInteractiveChallenge,
    KeyboardInteractivePromptField, SessionEvent, SessionState, SshSession,
};
pub use tmux::{probe_tmux_sessions, TmuxProbeResult, TmuxSessionInfo};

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
