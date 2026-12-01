use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

use russh::client::{ChannelOpenHandle, Handle};
use russh::Channel;
use serde::{Deserialize, Serialize};
use tokio::io::{AsyncRead, AsyncWrite, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{watch, RwLock};
use tokio::task::JoinHandle;
use uuid::Uuid;

use crate::error::CoreError;
use crate::ssh::proxy::accept_socks5_dynamic_connect;
use crate::ssh::session::SshClientHandler;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PortForwardKind {
    Local,
    Remote,
    Dynamic,
}

impl PortForwardKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Local => "local",
            Self::Remote => "remote",
            Self::Dynamic => "dynamic",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, CoreError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "local" => Ok(Self::Local),
            "remote" => Ok(Self::Remote),
            "dynamic" => Ok(Self::Dynamic),
            other => Err(CoreError::InvalidArgument(format!(
                "invalid port forward kind: {other}"
            ))),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StartPortForwardSpec {
    pub rule_id: Option<String>,
    pub name: String,
    pub kind: PortForwardKind,
    pub bind_host: String,
    pub bind_port: u16,
    pub target_host: String,
    pub target_port: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivePortForwardInfo {
    pub forward_id: String,
    pub rule_id: Option<String>,
    pub name: String,
    pub kind: PortForwardKind,
    pub bind_host: String,
    pub bind_port: u16,
    pub target_host: String,
    pub target_port: u16,
    pub active_connections: usize,
    pub total_connections: u64,
    pub failed_connections: u64,
    pub bytes_tx: u64,
    pub bytes_rx: u64,
    pub last_error: Option<String>,
}

#[derive(Default)]
pub struct ForwardMetrics {
    pub active_connections: AtomicUsize,
    pub total_connections: AtomicU64,
    pub failed_connections: AtomicU64,
    pub bytes_tx: AtomicU64,
    pub bytes_rx: AtomicU64,
    last_error: Mutex<Option<String>>,
}

impl ForwardMetrics {
    pub fn record_error(&self, message: impl Into<String>) {
        self.failed_connections.fetch_add(1, Ordering::Relaxed);
        let mut guard = self
            .last_error
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = Some(message.into());
    }

    pub fn clear_error(&self) {
        let mut guard = self
            .last_error
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        *guard = None;
    }

    pub fn last_error(&self) -> Option<String> {
        self.last_error
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .clone()
    }
}

#[derive(Clone)]
pub struct RemoteForwardEntry {
    pub forward_id: String,
    pub bind_host: String,
    pub bind_port: u16,
    pub target_host: String,
    pub target_port: u16,
    pub metrics: Arc<ForwardMetrics>,
}

/// Shared registry passed into `SshClientHandler` so server-initiated `forwarded-tcpip`
/// channels (`-R` remote port forwards) are dispatched to the configured local destination.
#[derive(Default)]
pub struct RemoteForwardRegistry {
    entries: RwLock<Vec<RemoteForwardEntry>>,
}

impl RemoteForwardRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn register(&self, entry: RemoteForwardEntry) {
        self.entries.write().await.push(entry);
    }

    pub async fn unregister(&self, forward_id: &str) -> Option<RemoteForwardEntry> {
        let mut guard = self.entries.write().await;
        let idx = guard.iter().position(|e| e.forward_id == forward_id)?;
        Some(guard.remove(idx))
    }

    pub async fn clear(&self) -> Vec<RemoteForwardEntry> {
        let mut guard = self.entries.write().await;
        std::mem::take(&mut *guard)
    }

    pub async fn find_target(
        &self,
        connected_address: &str,
        connected_port: u32,
    ) -> Option<RemoteForwardEntry> {
        let port = u16::try_from(connected_port).ok()?;
        let guard = self.entries.read().await;
        // Prefer exact (address, port) match first
        if let Some(exact) = guard
            .iter()
            .find(|e| e.bind_port == port && e.bind_host.eq_ignore_ascii_case(connected_address))
        {
            return Some(exact.clone());
        }
        // Fallback match by port (OpenSSH often reports "localhost", "::1", "127.0.0.1", or "")
        guard.iter().find(|e| e.bind_port == port).cloned()
    }

    pub async fn handle_incoming_channel(
        &self,
        channel: Channel<russh::client::Msg>,
        connected_address: &str,
        connected_port: u32,
        reply: ChannelOpenHandle,
    ) {
        let Some(entry) = self.find_target(connected_address, connected_port).await else {
            // Dropping `reply` automatically rejects with AdministrativelyProhibited.
            tracing::debug!(
                address = %connected_address,
                port = connected_port,
                "rejected unregistered remote forwarded-tcpip channel"
            );
            return;
        };

        let target_addr = (entry.target_host.clone(), entry.target_port);
        let metrics = Arc::clone(&entry.metrics);

        reply.accept().await;

        tokio::spawn(async move {
            let mut local_stream = match TcpStream::connect(&target_addr).await {
                Ok(stream) => {
                    metrics.clear_error();
                    stream
                }
                Err(err) => {
                    tracing::warn!(
                        host = %target_addr.0,
                        port = target_addr.1,
                        error = %err,
                        "remote forward local target connection failed"
                    );
                    metrics.record_error(format!(
                        "local target {}:{} unreachable: {err}",
                        target_addr.0, target_addr.1
                    ));
                    return;
                }
            };
            let _ = local_stream.set_nodelay(true);
            let mut ssh_stream = channel.into_stream();
            pump_bidirectional(&mut local_stream, &mut ssh_stream, metrics).await;
        });
    }
}

struct RunningForward {
    info_static: ActivePortForwardInfo,
    metrics: Arc<ForwardMetrics>,
    shutdown_tx: Option<watch::Sender<bool>>,
    task: Option<JoinHandle<()>>,
    remote_bind: Option<(String, u16)>,
}

/// Manages all active Local (`-L`), Remote (`-R`), and Dynamic SOCKS5 (`-D`) port forwards
/// attached to a single SSH session.
pub struct PortForwardManager {
    ssh_handle: Arc<Handle<SshClientHandler>>,
    remote_registry: Arc<RemoteForwardRegistry>,
    active: RwLock<HashMap<String, RunningForward>>,
}

impl PortForwardManager {
    pub fn new(
        ssh_handle: Arc<Handle<SshClientHandler>>,
        remote_registry: Arc<RemoteForwardRegistry>,
    ) -> Self {
        Self {
            ssh_handle,
            remote_registry,
            active: RwLock::new(HashMap::new()),
        }
    }

    pub async fn list_active(&self) -> Vec<ActivePortForwardInfo> {
        let guard = self.active.read().await;
        let mut items: Vec<ActivePortForwardInfo> = guard
            .values()
            .map(|f| {
                let mut info = f.info_static.clone();
                info.active_connections = f.metrics.active_connections.load(Ordering::Relaxed);
                info.total_connections = f.metrics.total_connections.load(Ordering::Relaxed);
                info.failed_connections = f.metrics.failed_connections.load(Ordering::Relaxed);
                info.bytes_tx = f.metrics.bytes_tx.load(Ordering::Relaxed);
                info.bytes_rx = f.metrics.bytes_rx.load(Ordering::Relaxed);
                info.last_error = f.metrics.last_error();
                info
            })
            .collect();
        items.sort_by(|a, b| a.name.cmp(&b.name).then_with(|| a.bind_port.cmp(&b.bind_port)));
        items
    }

    pub async fn start(
        &self,
        spec: StartPortForwardSpec,
    ) -> Result<ActivePortForwardInfo, CoreError> {
        let bind_host = if spec.bind_host.trim().is_empty() {
            "127.0.0.1".to_string()
        } else {
            spec.bind_host.trim().to_string()
        };
        let target_host = if spec.target_host.trim().is_empty() {
            "127.0.0.1".to_string()
        } else {
            spec.target_host.trim().to_string()
        };

        if matches!(spec.kind, PortForwardKind::Local | PortForwardKind::Remote)
            && spec.target_port == 0
        {
            return Err(CoreError::InvalidArgument(
                "target port must be 1..=65535 for local/remote forwarding".into(),
            ));
        }

        let forward_id = Uuid::new_v4().to_string();
        let metrics = Arc::new(ForwardMetrics::default());

        match spec.kind {
            PortForwardKind::Local => {
                let listener = TcpListener::bind((bind_host.as_str(), spec.bind_port))
                    .await
                    .map_err(|e| {
                        CoreError::ConnectionFailed(format!(
                            "failed to bind local port {bind_host}:{}: {e}",
                            spec.bind_port
                        ))
                    })?;
                let actual_port = listener.local_addr()?.port();
                let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

                let handle = Arc::clone(&self.ssh_handle);
                let dst_host = target_host.clone();
                let dst_port = spec.target_port;
                let loop_metrics = Arc::clone(&metrics);

                let task = tokio::spawn(async move {
                    loop {
                        tokio::select! {
                            biased;
                            _ = shutdown_rx.changed() => {
                                if *shutdown_rx.borrow() {
                                    break;
                                }
                            }
                            accepted = listener.accept() => {
                                let Ok((mut local_stream, peer)) = accepted else {
                                    break;
                                };
                                let _ = local_stream.set_nodelay(true);
                                let h = Arc::clone(&handle);
                                let th = dst_host.clone();
                                let m = Arc::clone(&loop_metrics);
                                tokio::spawn(async move {
                                    match h
                                        .channel_open_direct_tcpip(
                                            th.clone(),
                                            u32::from(dst_port),
                                            peer.ip().to_string(),
                                            u32::from(peer.port()),
                                        )
                                        .await
                                    {
                                        Ok(channel) => {
                                            m.clear_error();
                                            let mut ssh_stream = channel.into_stream();
                                            pump_bidirectional(
                                                &mut local_stream,
                                                &mut ssh_stream,
                                                m,
                                            )
                                            .await;
                                        }
                                        Err(err) => {
                                            tracing::warn!(
                                                target_host = %th,
                                                target_port = dst_port,
                                                error = %err,
                                                "local port forward direct-tcpip channel open failed"
                                            );
                                            m.record_error(format!(
                                                "direct-tcpip {th}:{dst_port} failed: {err}"
                                            ));
                                        }
                                    }
                                });
                            }
                        }
                    }
                });

                let info = ActivePortForwardInfo {
                    forward_id: forward_id.clone(),
                    rule_id: spec.rule_id,
                    name: if spec.name.trim().is_empty() {
                        format!("L :{actual_port} → {target_host}:{}", spec.target_port)
                    } else {
                        spec.name.trim().to_string()
                    },
                    kind: PortForwardKind::Local,
                    bind_host,
                    bind_port: actual_port,
                    target_host,
                    target_port: spec.target_port,
                    active_connections: 0,
                    total_connections: 0,
                    failed_connections: 0,
                    bytes_tx: 0,
                    bytes_rx: 0,
                    last_error: None,
                };

                self.active.write().await.insert(
                    forward_id,
                    RunningForward {
                        info_static: info.clone(),
                        metrics,
                        shutdown_tx: Some(shutdown_tx),
                        task: Some(task),
                        remote_bind: None,
                    },
                );
                Ok(info)
            }
            PortForwardKind::Dynamic => {
                let listener = TcpListener::bind((bind_host.as_str(), spec.bind_port))
                    .await
                    .map_err(|e| {
                        CoreError::ConnectionFailed(format!(
                            "failed to bind SOCKS5 listener {bind_host}:{}: {e}",
                            spec.bind_port
                        ))
                    })?;
                let actual_port = listener.local_addr()?.port();
                let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

                let handle = Arc::clone(&self.ssh_handle);
                let loop_metrics = Arc::clone(&metrics);

                let task = tokio::spawn(async move {
                    loop {
                        tokio::select! {
                            biased;
                            _ = shutdown_rx.changed() => {
                                if *shutdown_rx.borrow() {
                                    break;
                                }
                            }
                            accepted = listener.accept() => {
                                let Ok((mut client_stream, peer)) = accepted else {
                                    break;
                                };
                                let _ = client_stream.set_nodelay(true);
                                let h = Arc::clone(&handle);
                                let m = Arc::clone(&loop_metrics);
                                tokio::spawn(async move {
                                    let Ok((dst_host, dst_port)) =
                                        accept_socks5_dynamic_connect(&mut client_stream).await
                                    else {
                                        return;
                                    };
                                    match h
                                        .channel_open_direct_tcpip(
                                            dst_host.clone(),
                                            u32::from(dst_port),
                                            peer.ip().to_string(),
                                            u32::from(peer.port()),
                                        )
                                        .await
                                    {
                                        Ok(channel) => {
                                            m.clear_error();
                                            if client_stream
                                                .write_all(&[0x05, 0x00, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                                                .await
                                                .is_err()
                                            {
                                                return;
                                            }
                                            let mut ssh_stream = channel.into_stream();
                                            pump_bidirectional(&mut client_stream, &mut ssh_stream, m)
                                                .await;
                                        }
                                        Err(err) => {
                                            tracing::warn!(
                                                target_host = %dst_host,
                                                target_port = dst_port,
                                                error = %err,
                                                "dynamic SOCKS5 direct-tcpip channel open failed"
                                            );
                                            m.record_error(format!(
                                                "SOCKS5 {dst_host}:{dst_port} failed: {err}"
                                            ));
                                            let _ = client_stream
                                                .write_all(&[0x05, 0x05, 0x00, 0x01, 0, 0, 0, 0, 0, 0])
                                                .await;
                                        }
                                    }
                                });
                            }
                        }
                    }
                });

                let info = ActivePortForwardInfo {
                    forward_id: forward_id.clone(),
                    rule_id: spec.rule_id,
                    name: if spec.name.trim().is_empty() {
                        format!("SOCKS5 {bind_host}:{actual_port}")
                    } else {
                        spec.name.trim().to_string()
                    },
                    kind: PortForwardKind::Dynamic,
                    bind_host,
                    bind_port: actual_port,
                    target_host: String::new(),
                    target_port: 0,
                    active_connections: 0,
                    total_connections: 0,
                    failed_connections: 0,
                    bytes_tx: 0,
                    bytes_rx: 0,
                    last_error: None,
                };

                self.active.write().await.insert(
                    forward_id,
                    RunningForward {
                        info_static: info.clone(),
                        metrics,
                        shutdown_tx: Some(shutdown_tx),
                        task: Some(task),
                        remote_bind: None,
                    },
                );
                Ok(info)
            }
            PortForwardKind::Remote => {
                let assigned = self
                    .ssh_handle
                    .tcpip_forward(bind_host.clone(), u32::from(spec.bind_port))
                    .await
                    .map_err(|e| {
                        CoreError::ChannelFailed(format!(
                            "remote server rejected port forward {bind_host}:{}: {e}",
                            spec.bind_port
                        ))
                    })?;

                let actual_port = if assigned > 0 {
                    u16::try_from(assigned).unwrap_or(spec.bind_port)
                } else {
                    spec.bind_port
                };

                self.remote_registry
                    .register(RemoteForwardEntry {
                        forward_id: forward_id.clone(),
                        bind_host: bind_host.clone(),
                        bind_port: actual_port,
                        target_host: target_host.clone(),
                        target_port: spec.target_port,
                        metrics: Arc::clone(&metrics),
                    })
                    .await;

                let info = ActivePortForwardInfo {
                    forward_id: forward_id.clone(),
                    rule_id: spec.rule_id,
                    name: if spec.name.trim().is_empty() {
                        format!("R :{actual_port} → {target_host}:{}", spec.target_port)
                    } else {
                        spec.name.trim().to_string()
                    },
                    kind: PortForwardKind::Remote,
                    bind_host: bind_host.clone(),
                    bind_port: actual_port,
                    target_host,
                    target_port: spec.target_port,
                    active_connections: 0,
                    total_connections: 0,
                    failed_connections: 0,
                    bytes_tx: 0,
                    bytes_rx: 0,
                    last_error: None,
                };

                self.active.write().await.insert(
                    forward_id,
                    RunningForward {
                        info_static: info.clone(),
                        metrics,
                        shutdown_tx: None,
                        task: None,
                        remote_bind: Some((bind_host, actual_port)),
                    },
                );
                Ok(info)
            }
        }
    }

    pub async fn stop(&self, forward_id: &str) -> Result<bool, CoreError> {
        let Some(entry) = self.active.write().await.remove(forward_id) else {
            return Ok(false);
        };
        if let Some(tx) = entry.shutdown_tx {
            let _ = tx.send(true);
        }
        if let Some(task) = entry.task {
            task.abort();
        }
        if let Some((bind_host, bind_port)) = entry.remote_bind {
            let _ = self.remote_registry.unregister(forward_id).await;
            let _ = self
                .ssh_handle
                .cancel_tcpip_forward(bind_host, u32::from(bind_port))
                .await;
        }
        Ok(true)
    }

    pub async fn stop_all(&self) {
        let all: Vec<(String, RunningForward)> = {
            let mut guard = self.active.write().await;
            guard.drain().collect()
        };
        let _ = self.remote_registry.clear().await;
        for (_, entry) in all {
            if let Some(tx) = entry.shutdown_tx {
                let _ = tx.send(true);
            }
            if let Some(task) = entry.task {
                task.abort();
            }
            if let Some((bind_host, bind_port)) = entry.remote_bind {
                let _ = self
                    .ssh_handle
                    .cancel_tcpip_forward(bind_host, u32::from(bind_port))
                    .await;
            }
        }
    }
}

async fn pump_bidirectional<A, B>(local: &mut A, remote: &mut B, metrics: Arc<ForwardMetrics>)
where
    A: AsyncRead + AsyncWrite + Unpin,
    B: AsyncRead + AsyncWrite + Unpin,
{
    metrics.active_connections.fetch_add(1, Ordering::Relaxed);
    metrics.total_connections.fetch_add(1, Ordering::Relaxed);
    if let Ok((tx, rx)) = tokio::io::copy_bidirectional(local, remote).await {
        metrics.bytes_tx.fetch_add(tx, Ordering::Relaxed);
        metrics.bytes_rx.fetch_add(rx, Ordering::Relaxed);
    }
    metrics.active_connections.fetch_sub(1, Ordering::Relaxed);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_metrics_tracks_and_clears_last_error() {
        let metrics = ForwardMetrics::default();
        assert_eq!(metrics.failed_connections.load(Ordering::Relaxed), 0);
        assert_eq!(metrics.last_error(), None);

        metrics.record_error("direct-tcpip 127.0.0.1:3004 failed: channel open failure");
        assert_eq!(metrics.failed_connections.load(Ordering::Relaxed), 1);
        assert_eq!(
            metrics.last_error().as_deref(),
            Some("direct-tcpip 127.0.0.1:3004 failed: channel open failure")
        );

        metrics.record_error("second failure");
        assert_eq!(metrics.failed_connections.load(Ordering::Relaxed), 2);
        assert_eq!(metrics.last_error().as_deref(), Some("second failure"));

        metrics.clear_error();
        assert_eq!(metrics.failed_connections.load(Ordering::Relaxed), 2);
        assert_eq!(metrics.last_error(), None);
    }

    #[test]
    fn active_forward_info_serializes_error_fields_camel_case() {
        let info = ActivePortForwardInfo {
            forward_id: "fwd-1".into(),
            rule_id: Some("rule-1".into()),
            name: "Local test".into(),
            kind: PortForwardKind::Local,
            bind_host: "127.0.0.1".into(),
            bind_port: 9999,
            target_host: "127.0.0.1".into(),
            target_port: 3004,
            active_connections: 0,
            total_connections: 1,
            failed_connections: 2,
            bytes_tx: 128,
            bytes_rx: 256,
            last_error: Some("direct-tcpip 127.0.0.1:3004 failed: rejected".into()),
        };

        let value = serde_json::to_value(&info).expect("serialize ActivePortForwardInfo");
        assert_eq!(value["failedConnections"], 2);
        assert_eq!(
            value["lastError"],
            "direct-tcpip 127.0.0.1:3004 failed: rejected"
        );
    }
}
