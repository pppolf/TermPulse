use std::sync::{Arc, Mutex};
use std::time::Duration;

use russh::client::{self, Config, Handle, Handler, Msg};
use russh::keys::agent::client::{AgentClient, AgentStream};
use russh::keys::agent::AgentIdentity;
use russh::keys::{self, HashAlg, PrivateKeyWithHashAlg, PublicKeyOrCertificate};
use russh::{ChannelMsg, Disconnect};
use serde::{Deserialize, Serialize};
use tokio::sync::{mpsc, RwLock};
use zeroize::Zeroizing;

use crate::error::CoreError;
use crate::ssh::backpressure::{BackpressureConfig, FlowController};
use crate::ssh::host_key::{
    HostKeyChallenge, HostKeyDecision, HostKeyPrompter, HostKeyRecord, HostKeyStatus,
    KnownHostsStore,
};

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
}

#[derive(Debug, Clone)]
pub struct JumpHopConfig {
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub auth: AuthMethod,
    pub keepalive_interval_secs: u64,
    pub connect_timeout_secs: u64,
}

#[derive(Debug, Clone)]
pub struct ConnectConfig {
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub auth: AuthMethod,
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
}

pub struct SshSession {
    handle: Arc<Handle<SshClientHandler>>,
    _jump_handles: Vec<Arc<Handle<SshClientHandler>>>,
    write_tx: mpsc::UnboundedSender<PtyControlCmd>,
    flow: Arc<FlowController>,
    state: Arc<RwLock<SessionState>>,
}

async fn connect_local_agent(
) -> Result<AgentClient<Box<dyn AgentStream + Send + Unpin>>, CoreError> {
    #[cfg(unix)]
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

    #[cfg(not(any(unix, windows)))]
    {
        Err(CoreError::AuthenticationFailed(
            "local SSH agent is not supported on this platform".into(),
        ))
    }
}

async fn authenticate_handle(
    handle: &mut Handle<SshClientHandler>,
    username: &str,
    auth: &AuthMethod,
) -> Result<(), CoreError> {
    let auth_result = match auth {
        AuthMethod::Password(password) => {
            let res = handle
                .authenticate_password(username, password.as_str())
                .await
                .map_err(|e| CoreError::AuthenticationFailed(e.to_string()))?;
            if res.success() {
                res
            } else {
                // Fallback to keyboard-interactive (common on PAM/hardened OpenSSH servers)
                match handle
                    .authenticate_keyboard_interactive_start(username, None)
                    .await
                {
                    Ok(client::KeyboardInteractiveAuthResponse::InfoRequest {
                        prompts, ..
                    }) => {
                        let replies = prompts
                            .iter()
                            .map(|_| password.as_str().to_string())
                            .collect();
                        match handle
                            .authenticate_keyboard_interactive_respond(replies)
                            .await
                        {
                            Ok(client::KeyboardInteractiveAuthResponse::Success) => {
                                russh::client::AuthResult::Success
                            }
                            _ => res,
                        }
                    }
                    Ok(client::KeyboardInteractiveAuthResponse::Success) => {
                        russh::client::AuthResult::Success
                    }
                    _ => res,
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
            let mut succeeded = false;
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
                    if res.success() {
                        succeeded = true;
                        break;
                    }
                }
            }

            if succeeded {
                russh::client::AuthResult::Success
            } else {
                return Err(CoreError::AuthenticationFailed(
                    "server rejected all identities offered by local SSH agent".into(),
                ));
            }
        }
    };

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
    known_hosts: Arc<dyn KnownHostsStore>,
    prompter: Arc<dyn HostKeyPrompter>,
    event_tx: mpsc::UnboundedSender<SessionEvent>,
) -> Result<Handle<SshClientHandler>, CoreError> {
    let rejection = Arc::new(Mutex::new(None));
    let handler = SshClientHandler {
        hostname: hostname.to_string(),
        port,
        known_hosts,
        prompter,
        rejection: Arc::clone(&rejection),
        event_tx: event_tx.clone(),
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

    authenticate_handle(&mut handle, username, auth).await?;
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
                Arc::clone(&known_hosts),
                Arc::clone(&prompter),
                event_tx.clone(),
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
        let handle = match connect_single_hop(
            &config.hostname,
            config.port,
            &config.username,
            &config.auth,
            target_ssh_cfg,
            config.connect_timeout_secs,
            via_jump,
            known_hosts,
            prompter,
            event_tx.clone(),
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

    pub async fn open_exec_channel(&self) -> Result<russh::Channel<Msg>, CoreError> {
        self.handle
            .channel_open_session()
            .await
            .map_err(|e| CoreError::ChannelFailed(e.to_string()))
    }
}
