use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::client::{self, ChannelOpenHandle, Config, Handle, Handler, Msg, Session as RusshClientSession};
use russh::keys::agent::client::{AgentClient, AgentStream};
use russh::keys::agent::AgentIdentity;
use russh::keys::{self, HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::{Channel, ChannelMsg, Disconnect, MethodKind};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, RwLock};
use zeroize::Zeroizing;

use crate::error::CoreError;
use crate::ssh::backpressure::{BackpressureConfig, FlowController};
use crate::ssh::forward::RemoteForwardRegistry;
use crate::ssh::host_key::{
    BoxFuture, HostKeyChallenge, HostKeyDecision, HostKeyPrompter, HostKeyRecord, HostKeyStatus,
    KnownHostsStore,
};
use crate::ssh::proxy::{connect_via_proxy, ResolvedProxy};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionState {
    Connecting,
    VerifyingHostKey,
    Authenticating,
    Connected,
    Disconnected,
}

#[derive(Debug, Clone)]
pub enum AuthMethod {
    Password(Zeroizing<String>),
    PrivateKey {
        pem: Zeroizing<String>,
        passphrase: Option<Zeroizing<String>>,
    },
    /// Authenticates via local OS SSH Agent (`SSH_AUTH_SOCK` on macOS/Linux;
    /// OpenSSH Named Pipe or Pageant fallback on Windows).
    Agent,
    /// Authenticates interactively via RFC 4256 keyboard-interactive prompts (PAM / 2FA / OTP).
    KeyboardInteractive,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyboardInteractivePromptField {
    pub prompt: String,
    pub echo: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KeyboardInteractiveChallenge {
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub name: String,
    pub instructions: String,
    pub prompts: Vec<KeyboardInteractivePromptField>,
}

/// Interactive handler invoked when a server requests keyboard-interactive (PAM / 2FA / OTP)
/// authentication challenges. Returning `None` cancels authentication.
pub trait AuthPrompter: Send + Sync {
    fn prompt_keyboard_interactive(
        &self,
        challenge: KeyboardInteractiveChallenge,
    ) -> BoxFuture<'_, Option<Vec<Zeroizing<String>>>>;
}

#[derive(Debug, Clone)]
pub struct JumpHopConfig {
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub auth: AuthMethod,
    pub proxy: Option<ResolvedProxy>,
    pub keepalive_interval_secs: u64,
    pub connect_timeout_secs: u64,
}

#[derive(Debug, Clone)]
pub struct ConnectConfig {
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub auth: AuthMethod,
    /// Optional SOCKS5 / HTTP CONNECT proxy used when connecting directly (no jump chain).
    pub proxy: Option<ResolvedProxy>,
    /// Optional ordered list of bastion/jump hops traversed before reaching `hostname:port`.
    pub jump_chain: Vec<JumpHopConfig>,
    pub term: String,
    pub cols: u32,
    pub rows: u32,
    pub keepalive_interval_secs: u64,
    pub keepalive_max: usize,
    pub connect_timeout_secs: u64,
    pub backpressure: BackpressureConfig,
}

impl ConnectConfig {
    pub fn new(
        hostname: impl Into<String>,
        port: u16,
        username: impl Into<String>,
        auth: AuthMethod,
    ) -> Self {
        Self {
            hostname: hostname.into(),
            port,
            username: username.into(),
            auth,
            proxy: None,
            jump_chain: Vec::new(),
            term: "xterm-256color".to_string(),
            cols: 80,
            rows: 24,
            keepalive_interval_secs: 30,
            keepalive_max: 3,
            connect_timeout_secs: 15,
            backpressure: BackpressureConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum SessionEvent {
    Output {
        seq: u64,
        data: Vec<u8>,
    },
    StateChanged {
        state: SessionState,
        reason: Option<String>,
    },
    Closed {
        exit_status: Option<u32>,
        reason: Option<String>,
    },
}

enum PtyControlCmd {
    Write(Vec<u8>),
    Resize { cols: u32, rows: u32 },
    Close,
}

#[derive(Debug, Clone)]
enum HostKeyRejection {
    Rejected {
        hostname: String,
        port: u16,
        fingerprint_sha256: String,
    },
    Changed {
        hostname: String,
        port: u16,
        key_type: String,
        old_fingerprint: String,
        new_fingerprint: String,
    },
}

pub struct SshClientHandler {
    hostname: String,
    port: u16,
    known_hosts: Arc<dyn KnownHostsStore>,
    prompter: Arc<dyn HostKeyPrompter>,
    rejection: Arc<Mutex<Option<HostKeyRejection>>>,
    event_tx: mpsc::UnboundedSender<SessionEvent>,
    remote_forwards: Arc<RemoteForwardRegistry>,
}

impl Handler for SshClientHandler {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        server_public_key: &PublicKeyOrCertificate,
    ) -> Result<bool, Self::Error> {
        let pubkey = server_public_key.public_key();
        let key_type = pubkey.algorithm().as_str().to_string();
        let fingerprint_sha256 = pubkey.fingerprint(HashAlg::Sha256).to_string();
        let public_key_openssh = pubkey.to_openssh().unwrap_or_default();

        let _ = self.event_tx.send(SessionEvent::StateChanged {
            state: SessionState::VerifyingHostKey,
            reason: None,
        });

        let existing = self.known_hosts.lookup(&self.hostname, self.port, &key_type);

        let challenge = match existing {
            Some(record) if record.fingerprint_sha256 == fingerprint_sha256 => {
                tracing::debug!(
                    host = %self.hostname,
                    port = self.port,
                    key_type = %key_type,
                    "host key matched known_hosts"
                );
                return Ok(true);
            }
            Some(record) => HostKeyChallenge {
                hostname: self.hostname.clone(),
                port: self.port,
                key_type: key_type.clone(),
                status: HostKeyStatus::Changed,
                new_fingerprint: fingerprint_sha256.clone(),
                old_fingerprint: Some(record.fingerprint_sha256),
                public_key_openssh: public_key_openssh.clone(),
            },
            None => HostKeyChallenge {
                hostname: self.hostname.clone(),
                port: self.port,
                key_type: key_type.clone(),
                status: HostKeyStatus::New,
                new_fingerprint: fingerprint_sha256.clone(),
                old_fingerprint: None,
                public_key_openssh: public_key_openssh.clone(),
            },
        };

        let old_fp = challenge.old_fingerprint.clone();
        let status = challenge.status;
        let decision = self.prompter.verify(challenge).await;

        match decision {
            HostKeyDecision::AcceptAndSave => {
                self.known_hosts.upsert(HostKeyRecord {
                    hostname: self.hostname.clone(),
                    port: self.port,
                    key_type,
                    fingerprint_sha256,
                    public_key_openssh,
                });
                Ok(true)
            }
            HostKeyDecision::AcceptOnce => Ok(true),
            HostKeyDecision::Reject => {
                if let Ok(mut guard) = self.rejection.lock() {
                    *guard = Some(match (status, old_fp) {
                        (HostKeyStatus::Changed, Some(old_fingerprint)) => {
                            HostKeyRejection::Changed {
                                hostname: self.hostname.clone(),
                                port: self.port,
                                key_type,
                                old_fingerprint,
                                new_fingerprint: fingerprint_sha256,
                            }
                        }
                        _ => HostKeyRejection::Rejected {
                            hostname: self.hostname.clone(),
                            port: self.port,
                            fingerprint_sha256,
                        },
                    });
                }
                Ok(false)
            }
        }
    }

    async fn server_channel_open_forwarded_tcpip(
        &mut self,
        channel: Channel<Msg>,
        connected_address: &str,
        connected_port: u32,
        _originator_address: &str,
        _originator_port: u32,
        reply: ChannelOpenHandle,
        _session: &mut RusshClientSession,
    ) -> Result<(), Self::Error> {
        self.remote_forwards
            .handle_incoming_channel(channel, connected_address, connected_port, reply)
            .await;
        Ok(())
    }
}

pub struct SshSession {
    handle: Arc<Handle<SshClientHandler>>,
    _jump_handles: Vec<Arc<Handle<SshClientHandler>>>,
    remote_forwards: Arc<RemoteForwardRegistry>,
    write_tx: mpsc::UnboundedSender<PtyControlCmd>,
    flow: Arc<FlowController>,
    state: Arc<RwLock<SessionState>>,
}

async fn connect_local_agent(
) -> Result<AgentClient<Box<dyn AgentStream + Send + Unpin>>, CoreError> {
    #[cfg(all(unix, not(any(target_os = "android", target_os = "ios"))))]
    {
        let client = AgentClient::connect_env().await.map_err(|e| {
            CoreError::AuthenticationFailed(format!(
                "failed to connect local SSH agent (SSH_AUTH_SOCK): {e}"
            ))
        })?;
        Ok(client.dynamic())
    }

    #[cfg(windows)]
    {
        // Try Windows built-in OpenSSH Authentication Agent named pipe first, then Pageant
        if let Ok(pipe_client) =
            AgentClient::connect_named_pipe(r"\\.\pipe\openssh-ssh-agent").await
        {
            return Ok(pipe_client.dynamic());
        }
        let pageant_client = AgentClient::connect_pageant().await.map_err(|e| {
            CoreError::AuthenticationFailed(format!(
                "no running Windows OpenSSH Agent or Pageant found: {e}"
            ))
        })?;
        Ok(pageant_client.dynamic())
    }

    #[cfg(any(target_os = "android", target_os = "ios"))]
    {
        Err(CoreError::AuthenticationFailed(
            "local SSH agent is not available on mobile devices; use private key or password authentication".into(),
        ))
    }

    #[cfg(not(any(unix, windows)))]
    {
        Err(CoreError::AuthenticationFailed(
            "local SSH agent is not supported on this platform".into(),
        ))
    }
}

/// Detects whether a single keyboard-interactive prompt is a standard login password prompt
/// (and NOT an OTP / 2FA / verification code prompt).
pub(crate) fn is_plain_password_prompt(prompt: &str) -> bool {
    let lower = prompt.trim().to_ascii_lowercase();
    if lower.is_empty() {
        return false;
    }
    const OTP_KEYWORDS: &[&str] = &[
        "verification",
        "otp",
        "totp",
        "authenticator",
        "token",
        "passcode",
        "duo",
        "2fa",
        "mfa",
        "code",
        "验证码",
        "动态码",
        "口令码",
        "令牌",
    ];
    if OTP_KEYWORDS.iter().any(|k| lower.contains(k)) {
        return false;
    }
    lower.contains("password") || lower.contains("passwd") || lower.contains("密码")
}

#[allow(clippy::too_many_arguments)]
async fn run_keyboard_interactive(
    handle: &mut Handle<SshClientHandler>,
    hostname: &str,
    port: u16,
    username: &str,
    auto_password: Option<&Zeroizing<String>>,
    auth_prompter: Option<&Arc<dyn AuthPrompter>>,
) -> Result<russh::client::AuthResult, CoreError> {
    let mut response = handle
        .authenticate_keyboard_interactive_start(username, None)
        .await
        .map_err(|e| CoreError::AuthenticationFailed(e.to_string()))?;

    let mut used_auto_password = false;

    for _round in 0..8 {
        match response {
            client::KeyboardInteractiveAuthResponse::Success => {
                return Ok(russh::client::AuthResult::Success);
            }
            client::KeyboardInteractiveAuthResponse::Failure {
                remaining_methods,
                partial_success,
            } => {
                return Ok(russh::client::AuthResult::Failure {
                    remaining_methods,
                    partial_success,
                });
            }
            client::KeyboardInteractiveAuthResponse::InfoRequest {
                name,
                instructions,
                prompts,
            } => {
                // RFC 4256 allows empty-prompt rounds for server notices/banners.
                if prompts.is_empty() {
                    response = handle
                        .authenticate_keyboard_interactive_respond(Vec::new())
                        .await
                        .map_err(|e| CoreError::AuthenticationFailed(e.to_string()))?;
                    continue;
                }

                // Auto-answer a single plain password prompt once when falling back from password auth.
                if !used_auto_password
                    && prompts.len() == 1
                    && !prompts[0].echo
                    && is_plain_password_prompt(&prompts[0].prompt)
                {
                    if let Some(pwd) = auto_password.filter(|p| !p.is_empty()) {
                        used_auto_password = true;
                        response = handle
                            .authenticate_keyboard_interactive_respond(vec![pwd
                                .as_str()
                                .to_string()])
                            .await
                            .map_err(|e| CoreError::AuthenticationFailed(e.to_string()))?;
                        continue;
                    }
                }

                let Some(prompter) = auth_prompter else {
                    return Err(CoreError::AuthenticationFailed(
                        "server requires interactive keyboard-interactive / 2FA verification"
                            .into(),
                    ));
                };

                let challenge = KeyboardInteractiveChallenge {
                    hostname: hostname.to_string(),
                    port,
                    username: username.to_string(),
                    name,
                    instructions,
                    prompts: prompts
                        .into_iter()
                        .map(|p| KeyboardInteractivePromptField {
                            prompt: p.prompt,
                            echo: p.echo,
                        })
                        .collect(),
                };

                let Some(answers) = prompter.prompt_keyboard_interactive(challenge).await else {
                    let _ = handle
                        .disconnect(Disconnect::ByApplication, "authentication cancelled", "en")
                        .await;
                    return Err(CoreError::AuthenticationFailed(
                        "interactive authentication cancelled by user".into(),
                    ));
                };

                let plain_answers: Vec<String> =
                    answers.into_iter().map(|a| a.as_str().to_string()).collect();
                response = handle
                    .authenticate_keyboard_interactive_respond(plain_answers)
                    .await
                    .map_err(|e| CoreError::AuthenticationFailed(e.to_string()))?;
            }
        }
    }

    Err(CoreError::AuthenticationFailed(
        "keyboard-interactive authentication exceeded maximum challenge rounds".into(),
    ))
}

async fn authenticate_handle(
    handle: &mut Handle<SshClientHandler>,
    hostname: &str,
    port: u16,
    username: &str,
    auth: &AuthMethod,
    auth_prompter: Option<&Arc<dyn AuthPrompter>>,
) -> Result<(), CoreError> {
    let mut auth_result = match auth {
        AuthMethod::Password(password) => {
            let res = handle
                .authenticate_password(username, password.as_str())
                .await
                .map_err(|e| CoreError::AuthenticationFailed(e.to_string()))?;
            if res.success() {
                res
            } else {
                let kbd_allowed = matches!(
                    &res,
                    russh::client::AuthResult::Failure { remaining_methods, .. }
                        if remaining_methods.contains(&MethodKind::KeyboardInteractive)
                );
                if kbd_allowed {
                    run_keyboard_interactive(
                        handle,
                        hostname,
                        port,
                        username,
                        Some(password),
                        auth_prompter,
                    )
                    .await?
                } else {
                    res
                }
            }
        }
        AuthMethod::PrivateKey { pem, passphrase } => {
            let key = keys::decode_secret_key(
                pem.as_str(),
                passphrase.as_ref().map(|p| p.as_str()),
            )
            .map_err(|e| CoreError::KeyDecodeFailed(e.to_string()))?;

            let hash_alg = if key.algorithm().is_rsa() {
                handle
                    .best_supported_rsa_hash()
                    .await
                    .map_err(|e| CoreError::AuthenticationFailed(e.to_string()))?
                    .flatten()
            } else {
                None
            };

            let key_with_alg = PrivateKeyWithHashAlg::new(Arc::new(key), hash_alg);
            handle
                .authenticate_publickey(username, key_with_alg)
                .await
                .map_err(|e| CoreError::AuthenticationFailed(e.to_string()))?
        }
        AuthMethod::Agent => {
            let mut agent = connect_local_agent().await?;
            let identities = agent
                .request_identities()
                .await
                .map_err(|e| CoreError::AuthenticationFailed(format!("agent list keys failed: {e}")))?;

            if identities.is_empty() {
                return Err(CoreError::AuthenticationFailed(
                    "local SSH agent has no loaded identities (run `ssh-add`)".into(),
                ));
            }

            let mut rsa_hash_cache: Option<Option<HashAlg>> = None;
            let mut last_res: Option<russh::client::AuthResult> = None;
            for identity in identities {
                let pubkey = match identity {
                    AgentIdentity::PublicKey { key, .. } => key,
                    AgentIdentity::Certificate { certificate, .. } => {
                        russh::keys::PublicKey::new(certificate.public_key().clone(), "")
                    }
                };
                let hash_alg = if pubkey.algorithm().is_rsa() {
                    if rsa_hash_cache.is_none() {
                        rsa_hash_cache = Some(
                            handle
                                .best_supported_rsa_hash()
                                .await
                                .map_err(|e| CoreError::AuthenticationFailed(e.to_string()))?
                                .flatten(),
                        );
                    }
                    rsa_hash_cache.flatten()
                } else {
                    None
                };

                if let Ok(res) = handle
                    .authenticate_publickey_with(username, pubkey, hash_alg, &mut agent)
                    .await
                {
                    let is_partial = matches!(
                        &res,
                        russh::client::AuthResult::Failure {
                            partial_success: true,
                            ..
                        }
                    );
                    if res.success() || is_partial {
                        last_res = Some(res);
                        break;
                    }
                    last_res = Some(res);
                }
            }

            match last_res {
                Some(res) => res,
                None => {
                    return Err(CoreError::AuthenticationFailed(
                        "server rejected all identities offered by local SSH agent".into(),
                    ));
                }
            }
        }
        AuthMethod::KeyboardInteractive => {
            run_keyboard_interactive(handle, hostname, port, username, None, auth_prompter).await?
        }
    };

    // Multi-factor SSH (e.g. `AuthenticationMethods publickey,keyboard-interactive`):
    // if the first factor achieved partial success and server requests keyboard-interactive,
    // continue seamlessly into interactive 2FA verification.
    if let russh::client::AuthResult::Failure {
        remaining_methods,
        partial_success: true,
    } = &auth_result
    {
        if remaining_methods.contains(&MethodKind::KeyboardInteractive) {
            auth_result =
                run_keyboard_interactive(handle, hostname, port, username, None, auth_prompter)
                    .await?;
        }
    }

    if !auth_result.success() {
        let _ = handle
            .disconnect(Disconnect::ByApplication, "authentication failed", "en")
            .await;
        return Err(CoreError::AuthenticationFailed(
            "server rejected credentials".into(),
        ));
    }

    Ok(())
}

fn map_connect_error(
    err: russh::Error,
    rejection: &Arc<Mutex<Option<HostKeyRejection>>>,
) -> CoreError {
    if let Some(rej) = rejection.lock().ok().and_then(|mut g| g.take()) {
        return match rej {
            HostKeyRejection::Rejected {
                hostname,
                port,
                fingerprint_sha256,
            } => CoreError::HostKeyRejected {
                hostname,
                port,
                fingerprint_sha256,
            },
            HostKeyRejection::Changed {
                hostname,
                port,
                key_type,
                old_fingerprint,
                new_fingerprint,
            } => CoreError::HostKeyChanged {
                hostname,
                port,
                key_type,
                old_fingerprint,
                new_fingerprint,
            },
        };
    }
    CoreError::ConnectionFailed(err.to_string())
}

#[allow(clippy::too_many_arguments)]
async fn connect_single_hop(
    hostname: &str,
    port: u16,
    username: &str,
    auth: &AuthMethod,
    ssh_config: Arc<Config>,
    connect_timeout_secs: u64,
    via_jump: Option<&Handle<SshClientHandler>>,
    proxy: Option<&ResolvedProxy>,
    known_hosts: Arc<dyn KnownHostsStore>,
    prompter: Arc<dyn HostKeyPrompter>,
    auth_prompter: Option<&Arc<dyn AuthPrompter>>,
    event_tx: mpsc::UnboundedSender<SessionEvent>,
    remote_forwards: Arc<RemoteForwardRegistry>,
) -> Result<Handle<SshClientHandler>, CoreError> {
    let rejection = Arc::new(Mutex::new(None));
    let handler = SshClientHandler {
        hostname: hostname.to_string(),
        port,
        known_hosts,
        prompter,
        rejection: Arc::clone(&rejection),
        event_tx: event_tx.clone(),
        remote_forwards,
    };

    let timeout = Duration::from_secs(connect_timeout_secs.max(1));
    let mut handle = if let Some(jump) = via_jump {
        let tunnel = tokio::time::timeout(
            timeout,
            jump.channel_open_direct_tcpip(hostname, u32::from(port), "127.0.0.1", 0),
        )
        .await
        .map_err(|_| {
            CoreError::Timeout(format!(
                "opening ProxyJump tunnel to {hostname}:{port} timed out"
            ))
        })?
        .map_err(|e| {
            CoreError::ConnectionFailed(format!("ProxyJump tunnel to {hostname}:{port} failed: {e}"))
        })?;

        match tokio::time::timeout(
            timeout,
            client::connect_stream(ssh_config, tunnel.into_stream(), handler),
        )
        .await
        {
            Ok(Ok(h)) => h,
            Ok(Err(err)) => return Err(map_connect_error(err, &rejection)),
            Err(_) => {
                return Err(CoreError::Timeout(format!(
                    "SSH handshake via ProxyJump to {hostname}:{port} timed out"
                )));
            }
        }
    } else if let Some(proxy_cfg) = proxy {
        let stream = tokio::time::timeout(timeout, connect_via_proxy(proxy_cfg, hostname, port))
            .await
            .map_err(|_| {
                CoreError::Timeout(format!(
                    "connecting via proxy {}:{} to {hostname}:{port} timed out after {connect_timeout_secs}s",
                    proxy_cfg.host, proxy_cfg.port
                ))
            })??;

        match tokio::time::timeout(
            timeout,
            client::connect_stream(ssh_config, stream, handler),
        )
        .await
        {
            Ok(Ok(h)) => h,
            Ok(Err(err)) => return Err(map_connect_error(err, &rejection)),
            Err(_) => {
                return Err(CoreError::Timeout(format!(
                    "SSH handshake via proxy to {hostname}:{port} timed out"
                )));
            }
        }
    } else {
        match tokio::time::timeout(
            timeout,
            client::connect(ssh_config, (hostname, port), handler),
        )
        .await
        {
            Ok(Ok(h)) => h,
            Ok(Err(err)) => return Err(map_connect_error(err, &rejection)),
            Err(_) => {
                return Err(CoreError::Timeout(format!(
                    "connecting to {hostname}:{port} timed out after {connect_timeout_secs}s"
                )));
            }
        }
    };

    let _ = event_tx.send(SessionEvent::StateChanged {
        state: SessionState::Authenticating,
        reason: None,
    });

    authenticate_handle(&mut handle, hostname, port, username, auth, auth_prompter).await?;
    Ok(handle)
}

impl SshSession {
    /// Connects to the SSH server (directly or through any configured ProxyJump chain),
    /// verifies every hop's host key before sending credentials, authenticates, opens a PTY
    /// shell channel, and spawns independent write and backpressure-aware coalescing read loops.
    pub async fn connect(
        config: ConnectConfig,
        known_hosts: Arc<dyn KnownHostsStore>,
        prompter: Arc<dyn HostKeyPrompter>,
        event_tx: mpsc::UnboundedSender<SessionEvent>,
    ) -> Result<Self, CoreError> {
        Self::connect_with_auth_prompter(config, known_hosts, prompter, None, event_tx).await
    }

    /// Connects with an optional interactive [`AuthPrompter`] for keyboard-interactive / 2FA (OTP)
    /// authentication challenges across both bastion hops and the target server.
    pub async fn connect_with_auth_prompter(
        config: ConnectConfig,
        known_hosts: Arc<dyn KnownHostsStore>,
        prompter: Arc<dyn HostKeyPrompter>,
        auth_prompter: Option<Arc<dyn AuthPrompter>>,
        event_tx: mpsc::UnboundedSender<SessionEvent>,
    ) -> Result<Self, CoreError> {
        if config.hostname.trim().is_empty() {
            return Err(CoreError::InvalidArgument("hostname cannot be empty".into()));
        }
        if config.port == 0 {
            return Err(CoreError::InvalidArgument("port must be 1..=65535".into()));
        }
        if config.username.trim().is_empty() {
            return Err(CoreError::InvalidArgument("username cannot be empty".into()));
        }

        let _ = event_tx.send(SessionEvent::StateChanged {
            state: SessionState::Connecting,
            reason: None,
        });

        let mut jump_handles: Vec<Arc<Handle<SshClientHandler>>> = Vec::new();
        for hop in &config.jump_chain {
            let hop_ssh_cfg = Arc::new(Config {
                window_size: 256 * 1024,
                maximum_packet_size: 32 * 1024,
                channel_buffer_size: 32,
                nodelay: true,
                keepalive_interval: if hop.keepalive_interval_secs > 0 {
                    Some(Duration::from_secs(hop.keepalive_interval_secs))
                } else {
                    None
                },
                keepalive_max: 3,
                ..Default::default()
            });

            let prev = jump_handles.last().map(|h| h.as_ref());
            match connect_single_hop(
                &hop.hostname,
                hop.port,
                &hop.username,
                &hop.auth,
                hop_ssh_cfg,
                hop.connect_timeout_secs,
                prev,
                hop.proxy.as_ref(),
                Arc::clone(&known_hosts),
                Arc::clone(&prompter),
                auth_prompter.as_ref(),
                event_tx.clone(),
                Arc::new(RemoteForwardRegistry::new()),
            )
            .await
            {
                Ok(h) => jump_handles.push(Arc::new(h)),
                Err(err) => {
                    let _ = event_tx.send(SessionEvent::StateChanged {
                        state: SessionState::Disconnected,
                        reason: Some(err.to_string()),
                    });
                    return Err(err);
                }
            }
        }

        let target_ssh_cfg = Arc::new(Config {
            window_size: (config.backpressure.high_watermark_bytes as u32).max(256 * 1024),
            maximum_packet_size: 32 * 1024,
            channel_buffer_size: 16,
            nodelay: true,
            keepalive_interval: if config.keepalive_interval_secs > 0 {
                Some(Duration::from_secs(config.keepalive_interval_secs))
            } else {
                None
            },
            keepalive_max: config.keepalive_max.max(1),
            ..Default::default()
        });

        let via_jump = jump_handles.last().map(|h| h.as_ref());
        let target_remote_forwards = Arc::new(RemoteForwardRegistry::new());
        let handle = match connect_single_hop(
            &config.hostname,
            config.port,
            &config.username,
            &config.auth,
            target_ssh_cfg,
            config.connect_timeout_secs,
            via_jump,
            config.proxy.as_ref(),
            known_hosts,
            prompter,
            auth_prompter.as_ref(),
            event_tx.clone(),
            Arc::clone(&target_remote_forwards),
        )
        .await
        {
            Ok(h) => h,
            Err(err) => {
                let _ = event_tx.send(SessionEvent::StateChanged {
                    state: SessionState::Disconnected,
                    reason: Some(err.to_string()),
                });
                return Err(err);
            }
        };

        let channel = handle
            .channel_open_session()
            .await
            .map_err(|e| CoreError::ChannelFailed(e.to_string()))?;

        let (mut read_half, write_half) = channel.split();

        write_half
            .request_pty(
                true,
                &config.term,
                config.cols.max(1),
                config.rows.max(1),
                0,
                0,
                &[],
            )
            .await
            .map_err(|e| CoreError::ChannelFailed(e.to_string()))?;

        write_half
            .request_shell(true)
            .await
            .map_err(|e| CoreError::ChannelFailed(e.to_string()))?;

        let handle = Arc::new(handle);
        let flow = Arc::new(FlowController::new(config.backpressure));
        let state = Arc::new(RwLock::new(SessionState::Connected));
        let (write_tx, mut write_rx) = mpsc::unbounded_channel::<PtyControlCmd>();

        let _ = event_tx.send(SessionEvent::StateChanged {
            state: SessionState::Connected,
            reason: None,
        });

        // Dedicated write loop: never blocked by read backpressure so Ctrl+C is immediate.
        let write_handle_ref = Arc::clone(&handle);
        tokio::spawn(async move {
            while let Some(cmd) = write_rx.recv().await {
                match cmd {
                    PtyControlCmd::Write(bytes) => {
                        if let Err(err) = write_half.data_bytes(bytes).await {
                            tracing::debug!(error = %err, "PTY write failed");
                            break;
                        }
                    }
                    PtyControlCmd::Resize { cols, rows } => {
                        if let Err(err) =
                            write_half.window_change(cols.max(1), rows.max(1), 0, 0).await
                        {
                            tracing::debug!(error = %err, "PTY resize failed");
                        }
                    }
                    PtyControlCmd::Close => {
                        let _ = write_half.eof().await;
                        let _ = write_half.close().await;
                        let _ = write_handle_ref
                            .disconnect(Disconnect::ByApplication, "user disconnected", "en")
                            .await;
                        break;
                    }
                }
            }
        });

        // Coalescing backpressure-aware read loop.
        let read_flow = Arc::clone(&flow);
        let read_state = Arc::clone(&state);
        tokio::spawn(async move {
            let bp = read_flow.config();
            let flush_interval = Duration::from_millis(bp.flush_interval_ms.max(1));
            let mut batch: Vec<u8> = Vec::with_capacity(bp.max_batch_bytes);
            let mut seq: u64 = 0;
            let mut exit_status: Option<u32> = None;

            let flush_batch = |batch: &mut Vec<u8>,
                               seq: &mut u64,
                               flow: &FlowController,
                               tx: &mpsc::UnboundedSender<SessionEvent>| {
                if batch.is_empty() {
                    return;
                }
                *seq += 1;
                let data = std::mem::take(batch);
                flow.record_sent(data.len());
                let _ = tx.send(SessionEvent::Output { seq: *seq, data });
            };

            loop {
                read_flow.wait_if_paused().await;

                if batch.is_empty() {
                    match read_half.wait().await {
                        Some(ChannelMsg::Data { data }) => {
                            batch.extend_from_slice(&data);
                            if batch.len() >= bp.max_batch_bytes {
                                flush_batch(&mut batch, &mut seq, &read_flow, &event_tx);
                            }
                        }
                        Some(ChannelMsg::ExtendedData { data, .. }) => {
                            batch.extend_from_slice(&data);
                            if batch.len() >= bp.max_batch_bytes {
                                flush_batch(&mut batch, &mut seq, &read_flow, &event_tx);
                            }
                        }
                        Some(ChannelMsg::ExitStatus {
                            exit_status: status,
                        }) => {
                            exit_status = Some(status);
                        }
                        Some(ChannelMsg::Eof | ChannelMsg::Close) | None => {
                            break;
                        }
                        Some(_) => {}
                    }
                } else {
                    tokio::select! {
                        biased;
                        msg = read_half.wait() => {
                            match msg {
                                Some(ChannelMsg::Data { data }) | Some(ChannelMsg::ExtendedData { data, .. }) => {
                                    batch.extend_from_slice(&data);
                                    if batch.len() >= bp.max_batch_bytes {
                                        flush_batch(&mut batch, &mut seq, &read_flow, &event_tx);
                                    }
                                }
                                Some(ChannelMsg::ExitStatus { exit_status: status }) => {
                                    exit_status = Some(status);
                                }
                                Some(ChannelMsg::Eof | ChannelMsg::Close) | None => {
                                    flush_batch(&mut batch, &mut seq, &read_flow, &event_tx);
                                    break;
                                }
                                Some(_) => {}
                            }
                        }
                        _ = tokio::time::sleep(flush_interval) => {
                            flush_batch(&mut batch, &mut seq, &read_flow, &event_tx);
                        }
                    }
                }
            }

            flush_batch(&mut batch, &mut seq, &read_flow, &event_tx);
            read_flow.close();
            *read_state.write().await = SessionState::Disconnected;
            let _ = event_tx.send(SessionEvent::StateChanged {
                state: SessionState::Disconnected,
                reason: Some("remote session closed".into()),
            });
            let _ = event_tx.send(SessionEvent::Closed {
                exit_status,
                reason: None,
            });
        });

        Ok(Self {
            handle,
            _jump_handles: jump_handles,
            remote_forwards: target_remote_forwards,
            write_tx,
            flow,
            state,
        })
    }

    pub fn send_input(&self, data: Vec<u8>) -> Result<(), CoreError> {
        self.write_tx
            .send(PtyControlCmd::Write(data))
            .map_err(|_| CoreError::SessionClosed)
    }

    pub fn resize(&self, cols: u32, rows: u32) -> Result<(), CoreError> {
        self.write_tx
            .send(PtyControlCmd::Resize { cols, rows })
            .map_err(|_| CoreError::SessionClosed)
    }

    pub fn ack_output(&self, bytes: usize) {
        self.flow.ack(bytes);
    }

    pub fn unacked_bytes(&self) -> usize {
        self.flow.unacked_bytes()
    }

    pub async fn state(&self) -> SessionState {
        *self.state.read().await
    }

    pub fn disconnect(&self) -> Result<(), CoreError> {
        self.flow.close();
        let _ = self.write_tx.send(PtyControlCmd::Close);
        Ok(())
    }

    pub fn ssh_handle(&self) -> Arc<Handle<SshClientHandler>> {
        Arc::clone(&self.handle)
    }

    pub fn remote_forwards(&self) -> Arc<RemoteForwardRegistry> {
        Arc::clone(&self.remote_forwards)
    }

    pub async fn open_exec_channel(&self) -> Result<russh::Channel<Msg>, CoreError> {
        self.handle
            .channel_open_session()
            .await
            .map_err(|e| CoreError::ChannelFailed(e.to_string()))
    }

    /// Actively probes whether the SSH transport is still responsive (used on mobile
    /// foreground resume / network handoff to detect half-open sockets immediately).
    pub async fn probe_alive(&self, timeout: Duration) -> bool {
        if *self.state.read().await != SessionState::Connected || self.handle.is_closed() {
            return false;
        }
        match tokio::time::timeout(timeout, self.handle.channel_open_session()).await {
            Ok(Ok(ch)) => {
                let _ = ch.close().await;
                true
            }
            _ => {
                *self.state.write().await = SessionState::Disconnected;
                false
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::is_plain_password_prompt;

    #[test]
    fn classifies_plain_password_vs_otp_prompts() {
        assert!(is_plain_password_prompt("Password: "));
        assert!(is_plain_password_prompt("testuser@server's password:"));
        assert!(is_plain_password_prompt("请输入登录密码："));

        assert!(!is_plain_password_prompt("Verification code: "));
        assert!(!is_plain_password_prompt("Enter OTP token: "));
        assert!(!is_plain_password_prompt("Google Authenticator code:"));
        assert!(!is_plain_password_prompt("Duo two-factor passcode:"));
        assert!(!is_plain_password_prompt("请输入动态验证码："));
        assert!(!is_plain_password_prompt(""));
    }
}
