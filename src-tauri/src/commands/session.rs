use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;

use serde::{Deserialize, Serialize};
use ssh_core::db::HostConfig;
use ssh_core::error::{CoreError, ErrorPayload};
use ssh_core::secret::SecretStore;
use ssh_core::ssh::host_key::BoxFuture;
use ssh_core::ssh::{
    probe_tmux_sessions, AuthMethod, AuthPrompter, ConnectConfig, HostKeyChallenge,
    HostKeyDecision, HostKeyPrompter, JumpHopConfig, KeyboardInteractiveChallenge, PortForwardKind,
    ProxyConfig, ResolvedProxy, SessionEvent, SessionState, SshSession, StartPortForwardSpec,
    TmuxProbeResult,
};
use ssh_core::telemetry::ServerTelemetry;
use tauri::ipc::Channel;
use tauri::State;
use tokio::sync::{mpsc, oneshot, RwLock};
use uuid::Uuid;
use zeroize::Zeroizing;

use crate::state::{AppState, AuthChallengeReply, ManagedSession};

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AuthTypeDto {
    Password,
    PrivateKey,
    Agent,
    KeyboardInteractive,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectRequest {
    pub host_id: Option<String>,
    pub credential_id: Option<String>,
    pub jump_host_id: Option<String>,
    pub hostname: String,
    pub port: u16,
    pub username: String,
    pub auth_type: AuthTypeDto,
    pub password: Option<String>,
    pub private_key_pem: Option<String>,
    pub passphrase: Option<String>,
    pub keepalive_sec: Option<u64>,
    pub cols: Option<u32>,
    pub rows: Option<u32>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConnectResponse {
    pub session_id: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum TerminalEvent {
    Output {
        #[serde(rename = "sessionId")]
        session_id: String,
        seq: u64,
        data: Vec<u8>,
    },
    StateChanged {
        #[serde(rename = "sessionId")]
        session_id: String,
        state: SessionState,
        reason: Option<String>,
    },
    HostKeyPrompt {
        #[serde(rename = "sessionId")]
        session_id: String,
        #[serde(rename = "challengeId")]
        challenge_id: String,
        challenge: HostKeyChallenge,
    },
    AuthPrompt {
        #[serde(rename = "sessionId")]
        session_id: String,
        #[serde(rename = "challengeId")]
        challenge_id: String,
        challenge: KeyboardInteractiveChallenge,
    },
    Closed {
        #[serde(rename = "sessionId")]
        session_id: String,
        #[serde(rename = "exitStatus")]
        exit_status: Option<u32>,
        reason: Option<String>,
    },
}

struct TauriHostKeyPrompter {
    session_id: String,
    pending: Arc<RwLock<HashMap<String, oneshot::Sender<HostKeyDecision>>>>,
    channel: Channel<TerminalEvent>,
}

impl HostKeyPrompter for TauriHostKeyPrompter {
    fn verify(&self, challenge: HostKeyChallenge) -> BoxFuture<'_, HostKeyDecision> {
        Box::pin(async move {
            let challenge_id = Uuid::new_v4().to_string();
            let (tx, rx) = oneshot::channel();

            self.pending
                .write()
                .await
                .insert(challenge_id.clone(), tx);

            if self
                .channel
                .send(TerminalEvent::HostKeyPrompt {
                    session_id: self.session_id.clone(),
                    challenge_id: challenge_id.clone(),
                    challenge,
                })
                .is_err()
            {
                self.pending.write().await.remove(&challenge_id);
                return HostKeyDecision::Reject;
            }

            match tokio::time::timeout(Duration::from_secs(300), rx).await {
                Ok(Ok(decision)) => decision,
                _ => {
                    self.pending.write().await.remove(&challenge_id);
                    HostKeyDecision::Reject
                }
            }
        })
    }
}

struct TauriAuthPrompter {
    session_id: String,
    pending: Arc<RwLock<HashMap<String, oneshot::Sender<AuthChallengeReply>>>>,
    channel: Channel<TerminalEvent>,
}

impl AuthPrompter for TauriAuthPrompter {
    fn prompt_keyboard_interactive(
        &self,
        challenge: KeyboardInteractiveChallenge,
    ) -> BoxFuture<'_, AuthChallengeReply> {
        Box::pin(async move {
            let challenge_id = Uuid::new_v4().to_string();
            let (tx, rx) = oneshot::channel();

            self.pending
                .write()
                .await
                .insert(challenge_id.clone(), tx);

            if self
                .channel
                .send(TerminalEvent::AuthPrompt {
                    session_id: self.session_id.clone(),
                    challenge_id: challenge_id.clone(),
                    challenge,
                })
                .is_err()
            {
                self.pending.write().await.remove(&challenge_id);
                return None;
            }

            match tokio::time::timeout(Duration::from_secs(300), rx).await {
                Ok(Ok(answers)) => answers,
                _ => {
                    self.pending.write().await.remove(&challenge_id);
                    None
                }
            }
        })
    }
}

fn resolve_saved_credential_auth(
    credential_id: Option<&str>,
    override_password: Option<String>,
    override_pem: Option<String>,
    override_passphrase: Option<String>,
    fallback_auth_type: &AuthTypeDto,
    state: &AppState,
) -> Result<AuthMethod, ErrorPayload> {
    if let Some(cid) = credential_id.filter(|s| !s.trim().is_empty()) {
        if let Some(cred) = state
            .db
            .get_credential(cid)
            .map_err(|e| ErrorPayload::from(&e))?
        {
            if cred.auth_type == "agent" {
                return Ok(AuthMethod::Agent);
            }
            if cred.auth_type == "keyboard_interactive" {
                return Ok(AuthMethod::KeyboardInteractive);
            }

            let secret_bytes = match cred.secret_ref.as_deref() {
                Some(sref) => state
                    .secrets
                    .get(sref)
                    .map_err(|e| ErrorPayload::from(&e))?,
                None => None,
            };
            let secret_text = secret_bytes
                .and_then(|b| String::from_utf8(b.to_vec()).ok())
                .map(Zeroizing::new);

            if cred.auth_type == "private_key" {
                let pem = override_pem
                    .filter(|s| !s.trim().is_empty())
                    .map(Zeroizing::new)
                    .or(secret_text)
                    .ok_or_else(|| {
                        ErrorPayload::from(&CoreError::InvalidArgument(
                            "saved private key secret not found in secure storage".into(),
                        ))
                    })?;

                let stored_pass = cred
                    .secret_ref
                    .as_deref()
                    .and_then(|sref| {
                        state
                            .secrets
                            .get(&format!("{sref}:passphrase"))
                            .ok()
                            .flatten()
                    })
                    .and_then(|b| String::from_utf8(b.to_vec()).ok())
                    .map(Zeroizing::new);

                let passphrase = override_passphrase
                    .filter(|p| !p.is_empty())
                    .map(Zeroizing::new)
                    .or(stored_pass);

                return Ok(AuthMethod::PrivateKey { pem, passphrase });
            }

            let pwd = override_password
                .filter(|p| !p.is_empty())
                .map(Zeroizing::new)
                .or(secret_text)
                .unwrap_or_else(|| Zeroizing::new(String::new()));
            return Ok(AuthMethod::Password(pwd));
        }
    }

    match fallback_auth_type {
        AuthTypeDto::Agent => Ok(AuthMethod::Agent),
        AuthTypeDto::KeyboardInteractive => Ok(AuthMethod::KeyboardInteractive),
        AuthTypeDto::Password => Ok(AuthMethod::Password(Zeroizing::new(
            override_password.unwrap_or_default(),
        ))),
        AuthTypeDto::PrivateKey => {
            let pem = override_pem.unwrap_or_default();
            if pem.trim().is_empty() {
                return Err(ErrorPayload::from(&CoreError::InvalidArgument(
                    "private key PEM cannot be empty".into(),
                )));
            }
            let passphrase = override_passphrase
                .filter(|p| !p.is_empty())
                .map(Zeroizing::new);
            Ok(AuthMethod::PrivateKey {
                pem: Zeroizing::new(pem),
                passphrase,
            })
        }
    }
}

fn resolve_host_proxy(
    host: &HostConfig,
    state: &AppState,
) -> Result<Option<ResolvedProxy>, ErrorPayload> {
    let Some(raw) = host
        .proxy_json
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    else {
        return Ok(None);
    };

    let cfg: ProxyConfig = serde_json::from_str(raw).map_err(|e| {
        ErrorPayload::from(&CoreError::InvalidArgument(format!(
            "invalid proxy configuration for host {}: {e}",
            host.name
        )))
    })?;
    cfg.validate().map_err(|e| ErrorPayload::from(&e))?;

    let password = if cfg.has_password {
        state
            .secrets
            .get(&format!("proxy:{}", host.id))
            .map_err(|e| ErrorPayload::from(&e))?
            .and_then(|bytes| String::from_utf8(bytes.to_vec()).ok())
            .filter(|s| !s.is_empty())
            .map(Zeroizing::new)
    } else {
        None
    };

    Ok(Some(ResolvedProxy {
        kind: cfg.kind,
        host: cfg.host,
        port: cfg.port,
        username: cfg.username.filter(|u| !u.trim().is_empty()),
        password,
    }))
}

fn resolve_jump_chain(
    start_jump_host_id: Option<&str>,
    target_host_id: Option<&str>,
    state: &AppState,
) -> Result<Vec<JumpHopConfig>, ErrorPayload> {
    let mut visited = HashSet::new();
    if let Some(tid) = target_host_id {
        visited.insert(tid.to_string());
    }

    let mut reversed_hops = Vec::new();
    let mut next_id = start_jump_host_id
        .filter(|s| !s.trim().is_empty())
        .map(str::to_string);

    while let Some(hop_id) = next_id {
        if reversed_hops.len() >= 5 {
            return Err(ErrorPayload::from(&CoreError::InvalidArgument(
                "ProxyJump chain exceeds maximum depth of 5 hops".into(),
            )));
        }
        if !visited.insert(hop_id.clone()) {
            return Err(ErrorPayload::from(&CoreError::InvalidArgument(
                "cyclic ProxyJump configuration detected".into(),
            )));
        }

        let host = state
            .db
            .get_host(&hop_id)
            .map_err(|e| ErrorPayload::from(&e))?
            .ok_or_else(|| {
                ErrorPayload::from(&CoreError::InvalidArgument(format!(
                    "jump host not found: {hop_id}"
                )))
            })?;

        let auth = resolve_saved_credential_auth(
            host.credential_id.as_deref(),
            None,
            None,
            None,
            &AuthTypeDto::Agent,
            state,
        )?;
        let proxy = resolve_host_proxy(&host, state)?;

        reversed_hops.push(JumpHopConfig {
            hostname: host.hostname,
            port: host.port,
            username: host.username,
            auth,
            proxy,
            keepalive_interval_secs: u64::from(host.keepalive_sec),
            connect_timeout_secs: 15,
        });

        next_id = host.jump_host_id;
    }

    // Reverse so outermost bastion connects first, followed by inner hops toward target
    reversed_hops.reverse();
    Ok(reversed_hops)
}

#[tauri::command]
pub async fn session_connect(
    request: ConnectRequest,
    on_event: Channel<TerminalEvent>,
    state: State<'_, AppState>,
) -> Result<ConnectResponse, ErrorPayload> {
    let saved_host = match request.host_id.as_deref().filter(|s| !s.trim().is_empty()) {
        Some(hid) => state
            .db
            .get_host(hid)
            .map_err(|e| ErrorPayload::from(&e))?,
        None => None,
    };

    let effective_cred_id = request
        .credential_id
        .as_deref()
        .or_else(|| saved_host.as_ref().and_then(|h| h.credential_id.as_deref()));

    let auth = resolve_saved_credential_auth(
        effective_cred_id,
        request.password,
        request.private_key_pem,
        request.passphrase,
        &request.auth_type,
        &state,
    )?;

    let effective_jump_id = request
        .jump_host_id
        .as_deref()
        .or_else(|| saved_host.as_ref().and_then(|h| h.jump_host_id.as_deref()));

    let jump_chain = resolve_jump_chain(
        effective_jump_id,
        request.host_id.as_deref(),
        &state,
    )?;

    let target_proxy = match saved_host.as_ref() {
        Some(h) => resolve_host_proxy(h, &state)?,
        None => None,
    };

    let mut cfg = ConnectConfig::new(request.hostname, request.port, request.username, auth);
    cfg.proxy = target_proxy;
    cfg.jump_chain = jump_chain;
    if let Some(ka) = request.keepalive_sec {
        cfg.keepalive_interval_secs = ka;
    }
    if let Some(cols) = request.cols {
        cfg.cols = cols.max(1);
    }
    if let Some(rows) = request.rows {
        cfg.rows = rows.max(1);
    }

    let session_id = Uuid::new_v4().to_string();
    let (event_tx, mut event_rx) = mpsc::unbounded_channel::<SessionEvent>();
    let prompter = Arc::new(TauriHostKeyPrompter {
        session_id: session_id.clone(),
        pending: Arc::clone(&state.pending_hostkey_challenges),
        channel: on_event.clone(),
    });
    let auth_prompter: Arc<dyn AuthPrompter> = Arc::new(TauriAuthPrompter {
        session_id: session_id.clone(),
        pending: Arc::clone(&state.pending_auth_challenges),
        channel: on_event.clone(),
    });

    let sessions_map = Arc::clone(&state.sessions);
    let forward_session_id = session_id.clone();
    let forward_channel = on_event.clone();
    let (registered_tx, mut registered_rx) = oneshot::channel::<()>();

    let forward_task = tokio::spawn(async move {
        let mut is_registered = false;
        while let Some(ev) = event_rx.recv().await {
            if matches!(
                ev,
                SessionEvent::Output { .. }
                    | SessionEvent::StateChanged {
                        state: SessionState::Connected,
                        ..
                    }
            ) && !is_registered
            {
                let _ = (&mut registered_rx).await;
                is_registered = true;
            }
            let is_closed = matches!(ev, SessionEvent::Closed { .. });
            let mapped = match ev {
                SessionEvent::Output { seq, data } => TerminalEvent::Output {
                    session_id: forward_session_id.clone(),
                    seq,
                    data,
                },
                SessionEvent::StateChanged { state, reason } => TerminalEvent::StateChanged {
                    session_id: forward_session_id.clone(),
                    state,
                    reason,
                },
                SessionEvent::Closed {
                    exit_status,
                    reason,
                } => TerminalEvent::Closed {
                    session_id: forward_session_id.clone(),
                    exit_status,
                    reason,
                },
            };
            if forward_channel.send(mapped).is_err() {
                if let Some(managed) = sessions_map.write().await.remove(&forward_session_id) {
                    managed.forwards.stop_all().await;
                }
                break;
            }
            if is_closed {
                if let Some(managed) = sessions_map.write().await.remove(&forward_session_id) {
                    managed.forwards.stop_all().await;
                }
                break;
            }
        }
    });

    let session = match SshSession::connect_with_auth_prompter(
        cfg,
        Arc::clone(&state.known_hosts),
        prompter,
        Some(auth_prompter),
        event_tx,
    )
    .await
    {
        Ok(s) => Arc::new(s),
        Err(err) => {
            tracing::warn!(error = %err, "SSH session connect failed");
            tokio::time::sleep(Duration::from_millis(20)).await;
            forward_task.abort();
            return Err(ErrorPayload::from(&err));
        }
    };

    let managed = Arc::new(ManagedSession::new(session));
    state
        .sessions
        .write()
        .await
        .insert(session_id.clone(), Arc::clone(&managed));
    let _ = registered_tx.send(());

    if let Some(host) = saved_host.as_ref() {
        if let Ok(rules) = state.db.list_port_forward_rules(&host.id) {
            for rule in rules.into_iter().filter(|r| r.auto_start) {
                match PortForwardKind::parse(&rule.kind) {
                    Ok(kind) => {
                        let spec = StartPortForwardSpec {
                            rule_id: Some(rule.id.clone()),
                            name: rule.name.clone(),
                            kind,
                            bind_host: rule.bind_host.clone(),
                            bind_port: rule.bind_port,
                            target_host: rule.target_host.clone(),
                            target_port: rule.target_port,
                        };
                        if let Err(err) = managed.forwards.start(spec).await {
                            tracing::warn!(
                                host = %host.name,
                                rule = %rule.name,
                                error = %err,
                                "auto-start port forward rule failed"
                            );
                        }
                    }
                    Err(err) => {
                        tracing::warn!(
                            rule = %rule.name,
                            error = %err,
                            "invalid auto-start forward rule kind"
                        );
                    }
                }
            }
        }
    }

    Ok(ConnectResponse { session_id })
}

#[tauri::command]
pub async fn session_hostkey_decision(
    challenge_id: String,
    decision: HostKeyDecision,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    let sender = state
        .pending_hostkey_challenges
        .write()
        .await
        .remove(&challenge_id);

    if let Some(tx) = sender {
        let _ = tx.send(decision);
        Ok(())
    } else {
        Err(ErrorPayload::from(&CoreError::InvalidArgument(format!(
            "host key challenge not found or expired: {challenge_id}"
        ))))
    }
}

#[tauri::command]
pub async fn session_auth_reply(
    challenge_id: String,
    answers: Option<Vec<String>>,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    let sender = state
        .pending_auth_challenges
        .write()
        .await
        .remove(&challenge_id);

    if let Some(tx) = sender {
        let zeroized = answers.map(|list| list.into_iter().map(Zeroizing::new).collect());
        let _ = tx.send(zeroized);
        Ok(())
    } else {
        Err(ErrorPayload::from(&CoreError::InvalidArgument(format!(
            "auth challenge not found or expired: {challenge_id}"
        ))))
    }
}

#[tauri::command]
pub async fn session_input(
    session_id: String,
    data: Vec<u8>,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;

    managed
        .ssh
        .send_input(data)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub async fn session_resize(
    session_id: String,
    cols: u32,
    rows: u32,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;

    managed
        .ssh
        .resize(cols, rows)
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub async fn session_ack(
    session_id: String,
    bytes: usize,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    if let Some(managed) = state.sessions.read().await.get(&session_id).cloned() {
        managed.ssh.ack_output(bytes);
    }
    Ok(())
}

#[tauri::command]
pub async fn session_disconnect(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<(), ErrorPayload> {
    if let Some(managed) = state.sessions.write().await.remove(&session_id) {
        managed.forwards.stop_all().await;
        managed.ssh.disconnect().map_err(|e| ErrorPayload::from(&e))?;
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionProbeResult {
    pub alive: bool,
    pub reason: Option<String>,
}

#[tauri::command]
pub async fn session_probe(
    session_id: String,
    timeout_ms: Option<u64>,
    state: State<'_, AppState>,
) -> Result<SessionProbeResult, ErrorPayload> {
    let managed = state.sessions.read().await.get(&session_id).cloned();
    let Some(managed) = managed else {
        return Ok(SessionProbeResult {
            alive: false,
            reason: Some("Session was closed or reclaimed by the system".into()),
        });
    };

    let timeout = Duration::from_millis(timeout_ms.unwrap_or(3000).clamp(500, 10_000));
    let alive = managed.ssh.probe_alive(timeout).await;
    if !alive {
        if let Some(removed) = state.sessions.write().await.remove(&session_id) {
            removed.forwards.stop_all().await;
            let _ = removed.ssh.disconnect();
        }
        return Ok(SessionProbeResult {
            alive: false,
            reason: Some("SSH connection lost due to network change or background sleep".into()),
        });
    }
    Ok(SessionProbeResult {
        alive: true,
        reason: None,
    })
}

#[tauri::command]
pub async fn session_telemetry(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<ServerTelemetry, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;

    managed
        .telemetry
        .collect(&managed.ssh)
        .await
        .map_err(|e| ErrorPayload::from(&e))
}

#[tauri::command]
pub async fn session_list_tmux(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<TmuxProbeResult, ErrorPayload> {
    let managed = state
        .sessions
        .read()
        .await
        .get(&session_id)
        .cloned()
        .ok_or_else(|| ErrorPayload::from(&CoreError::SessionNotFound(session_id)))?;

    probe_tmux_sessions(&managed.ssh)
        .await
        .map_err(|e| ErrorPayload::from(&e))
}
