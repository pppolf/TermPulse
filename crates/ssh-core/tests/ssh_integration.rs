use std::path::PathBuf;
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ssh_core::error::CoreError;
use ssh_core::ssh::{
    AuthMethod, BackpressureConfig, ConnectConfig, HostKeyChallenge, HostKeyDecision,
    HostKeyPrompter, HostKeyStatus, JumpHopConfig, MemoryKnownHostsStore, SessionEvent, SshSession,
};
use tokio::sync::mpsc;
use zeroize::Zeroizing;

struct RecordingPrompter {
    decision_on_new: HostKeyDecision,
    decision_on_changed: HostKeyDecision,
    calls: AtomicUsize,
    challenges: Mutex<Vec<HostKeyChallenge>>,
}

impl RecordingPrompter {
    fn new(decision_on_new: HostKeyDecision, decision_on_changed: HostKeyDecision) -> Self {
        Self {
            decision_on_new,
            decision_on_changed,
            calls: AtomicUsize::new(0),
            challenges: Mutex::new(Vec::new()),
        }
    }

    fn call_count(&self) -> usize {
        self.calls.load(Ordering::SeqCst)
    }

    fn take_challenges(&self) -> Vec<HostKeyChallenge> {
        std::mem::take(&mut *self.challenges.lock().unwrap())
    }
}

impl HostKeyPrompter for RecordingPrompter {
    fn verify(
        &self,
        challenge: HostKeyChallenge,
    ) -> ssh_core::ssh::host_key::BoxFuture<'_, HostKeyDecision> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        let decision = match challenge.status {
            HostKeyStatus::New => self.decision_on_new,
            HostKeyStatus::Changed => self.decision_on_changed,
        };
        self.challenges.lock().unwrap().push(challenge);
        Box::pin(async move { decision })
    }
}

fn runtime_key_path(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .join("tests")
        .join("docker")
        .join(".runtime")
        .join(name)
}

async fn read_until_contains(
    rx: &mut mpsc::UnboundedReceiver<SessionEvent>,
    session: &SshSession,
    needle: &str,
    timeout: Duration,
) -> String {
    let mut collected = String::new();
    let deadline = tokio::time::Instant::now() + timeout;

    loop {
        if collected.contains(needle) {
            return collected;
        }
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        if remaining.is_zero() {
            panic!("timed out waiting for `{needle}` in PTY output. Collected:\n{collected}");
        }
        match tokio::time::timeout(remaining, rx.recv()).await {
            Ok(Some(SessionEvent::Output { data, .. })) => {
                session.ack_output(data.len());
                collected.push_str(&String::from_utf8_lossy(&data));
            }
            Ok(Some(_)) => {}
            Ok(None) => panic!("event stream closed before seeing `{needle}`. Collected:\n{collected}"),
            Err(_) => panic!("timed out waiting for `{needle}`. Collected:\n{collected}"),
        }
    }
}

#[tokio::test]
async fn password_auth_tofu_save_and_cached_reconnect() {
    let known_hosts = Arc::new(MemoryKnownHostsStore::new());
    let prompter = Arc::new(RecordingPrompter::new(
        HostKeyDecision::AcceptAndSave,
        HostKeyDecision::Reject,
    ));

    let (tx, mut rx) = mpsc::unbounded_channel();
    let cfg = ConnectConfig::new(
        "127.0.0.1",
        2221,
        "testuser",
        AuthMethod::Password(Zeroizing::new("testpass".to_string())),
    );

    let session = SshSession::connect(cfg.clone(), known_hosts.clone(), prompter.clone(), tx)
        .await
        .expect("first password connect should succeed");

    // First connection must trigger TOFU New prompt with SHA256 fingerprint
    assert_eq!(prompter.call_count(), 1);
    let challenges = prompter.take_challenges();
    assert_eq!(challenges.len(), 1);
    assert_eq!(challenges[0].status, HostKeyStatus::New);
    assert!(challenges[0].new_fingerprint.starts_with("SHA256:"));
    assert!(challenges[0].old_fingerprint.is_none());

    session
        .send_input(b"echo SSHWORK_P1_OK && pwd\n".to_vec())
        .expect("send command");
    let out = read_until_contains(&mut rx, &session, "SSHWORK_P1_OK", Duration::from_secs(5)).await;
    let out2 = if out.contains("/home/testuser") {
        out
    } else {
        read_until_contains(&mut rx, &session, "/home/testuser", Duration::from_secs(5)).await
    };
    assert!(out2.contains("/home/testuser"));
    session.disconnect().expect("disconnect");

    // Second connection to same host/port must hit known_hosts without prompting again
    let (tx2, _rx2) = mpsc::unbounded_channel();
    let session2 = SshSession::connect(cfg, known_hosts, prompter.clone(), tx2)
        .await
        .expect("second connect using cached known_hosts should succeed");
    assert_eq!(prompter.call_count(), 1, "known host should not reprompt");
    session2.disconnect().expect("disconnect 2");
}

#[tokio::test]
async fn public_key_auth_ed25519_encrypted_and_rsa() {
    let known_hosts = Arc::new(MemoryKnownHostsStore::new());
    let prompter = Arc::new(RecordingPrompter::new(
        HostKeyDecision::AcceptAndSave,
        HostKeyDecision::Reject,
    ));

    // 1. Plain Ed25519
    let ed_pem = std::fs::read_to_string(runtime_key_path("id_ed25519"))
        .expect("id_ed25519 fixture must exist");
    let (tx, mut rx) = mpsc::unbounded_channel();
    let session = SshSession::connect(
        ConnectConfig::new(
            "127.0.0.1",
            2221,
            "testuser",
            AuthMethod::PrivateKey {
                pem: Zeroizing::new(ed_pem),
                passphrase: None,
            },
        ),
        known_hosts.clone(),
        prompter.clone(),
        tx,
    )
    .await
    .expect("Ed25519 auth should succeed");
    session.send_input(b"echo ED25519_OK\n".to_vec()).unwrap();
    read_until_contains(&mut rx, &session, "ED25519_OK", Duration::from_secs(5)).await;
    session.disconnect().unwrap();

    // 2. Encrypted Ed25519 with wrong passphrase fails cleanly
    let ed_enc_pem = std::fs::read_to_string(runtime_key_path("id_ed25519_enc"))
        .expect("id_ed25519_enc fixture must exist");
    let (tx_bad, _rx_bad) = mpsc::unbounded_channel();
    let bad_res = SshSession::connect(
        ConnectConfig::new(
            "127.0.0.1",
            2221,
            "testuser",
            AuthMethod::PrivateKey {
                pem: Zeroizing::new(ed_enc_pem.clone()),
                passphrase: Some(Zeroizing::new("wrongpass".to_string())),
            },
        ),
        known_hosts.clone(),
        prompter.clone(),
        tx_bad,
    )
    .await;
    assert!(matches!(bad_res, Err(CoreError::KeyDecodeFailed(_))));

    // 3. Encrypted Ed25519 with correct passphrase succeeds
    let (tx_enc, mut rx_enc) = mpsc::unbounded_channel();
    let session_enc = SshSession::connect(
        ConnectConfig::new(
            "127.0.0.1",
            2221,
            "testuser",
            AuthMethod::PrivateKey {
                pem: Zeroizing::new(ed_enc_pem),
                passphrase: Some(Zeroizing::new("keypass".to_string())),
            },
        ),
        known_hosts.clone(),
        prompter.clone(),
        tx_enc,
    )
    .await
    .expect("encrypted Ed25519 auth should succeed");
    session_enc
        .send_input(b"echo ENC_KEY_OK\n".to_vec())
        .unwrap();
    read_until_contains(&mut rx_enc, &session_enc, "ENC_KEY_OK", Duration::from_secs(5)).await;
    session_enc.disconnect().unwrap();

    // 4. RSA-3072 key (negotiates rsa-sha2-512/256 with OpenSSH 9.9)
    let rsa_pem = std::fs::read_to_string(runtime_key_path("id_rsa"))
        .expect("id_rsa fixture must exist");
    let (tx_rsa, mut rx_rsa) = mpsc::unbounded_channel();
    let session_rsa = SshSession::connect(
        ConnectConfig::new(
            "127.0.0.1",
            2221,
            "testuser",
            AuthMethod::PrivateKey {
                pem: Zeroizing::new(rsa_pem),
                passphrase: None,
            },
        ),
        known_hosts,
        prompter,
        tx_rsa,
    )
    .await
    .expect("RSA auth should succeed");
    session_rsa.send_input(b"echo RSA_OK\n".to_vec()).unwrap();
    read_until_contains(&mut rx_rsa, &session_rsa, "RSA_OK", Duration::from_secs(5)).await;
    session_rsa.disconnect().unwrap();
}

#[tokio::test]
async fn host_key_change_blocks_before_sending_credentials() {
    let known_hosts = Arc::new(MemoryKnownHostsStore::new());
    let prompter = Arc::new(RecordingPrompter::new(
        HostKeyDecision::AcceptAndSave,
        HostKeyDecision::Reject,
    ));

    // Step 1: First connect to ssh-mitm (2223) and save initial host key
    let (tx1, _rx1) = mpsc::unbounded_channel();
    let s1 = SshSession::connect(
        ConnectConfig::new(
            "127.0.0.1",
            2223,
            "testuser",
            AuthMethod::Password(Zeroizing::new("testpass".to_string())),
        ),
        known_hosts.clone(),
        prompter.clone(),
        tx1,
    )
    .await
    .expect("initial connect to ssh-mitm should succeed");
    s1.disconnect().unwrap();
    let first_challenge = prompter.take_challenges().pop().unwrap();
    let old_fp = first_challenge.new_fingerprint;

    // Step 2: Rotate host keys on termpulse-test-mitm container
    let status = Command::new("docker")
        .args(["exec", "termpulse-test-mitm", "/usr/local/bin/rotate-host-keys.sh"])
        .status()
        .expect("docker exec rotate-host-keys.sh must run");
    assert!(status.success(), "host key rotation script must succeed");
    tokio::time::sleep(Duration::from_millis(800)).await;

    // Step 3: Reconnect with intentionally wrong password -> MUST fail with HostKeyChanged BEFORE auth!
    let (tx2, _rx2) = mpsc::unbounded_channel();
    let res = SshSession::connect(
        ConnectConfig::new(
            "127.0.0.1",
            2223,
            "testuser",
            AuthMethod::Password(Zeroizing::new("never-sent-password".to_string())),
        ),
        known_hosts,
        prompter.clone(),
        tx2,
    )
    .await;

    match res {
        Err(CoreError::HostKeyChanged {
            hostname,
            port,
            old_fingerprint,
            new_fingerprint,
            ..
        }) => {
            assert_eq!(hostname, "127.0.0.1");
            assert_eq!(port, 2223);
            assert_eq!(old_fingerprint, old_fp);
            assert_ne!(old_fingerprint, new_fingerprint);
            assert!(new_fingerprint.starts_with("SHA256:"));
        }
        Ok(_) => panic!("connection must NOT succeed after host key changed"),
        Err(other) => panic!("expected HostKeyChanged, got: {other:?}"),
    }

    let change_challenge = prompter.take_challenges().pop().unwrap();
    assert_eq!(change_challenge.status, HostKeyStatus::Changed);
    assert_eq!(change_challenge.old_fingerprint.as_deref(), Some(old_fp.as_str()));
}

#[tokio::test]
async fn pty_resize_updates_remote_stty_dimensions() {
    let known_hosts = Arc::new(MemoryKnownHostsStore::new());
    let prompter = Arc::new(RecordingPrompter::new(
        HostKeyDecision::AcceptOnce,
        HostKeyDecision::Reject,
    ));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let session = SshSession::connect(
        ConnectConfig::new(
            "127.0.0.1",
            2221,
            "testuser",
            AuthMethod::Password(Zeroizing::new("testpass".to_string())),
        ),
        known_hosts,
        prompter,
        tx,
    )
    .await
    .expect("connect ok");

    session.resize(132, 41).expect("resize ok");
    tokio::time::sleep(Duration::from_millis(150)).await;
    session.send_input(b"stty size\n".to_vec()).unwrap();
    let out = read_until_contains(&mut rx, &session, "41 132", Duration::from_secs(5)).await;
    assert!(out.contains("41 132"));
    session.disconnect().unwrap();
}

#[tokio::test]
async fn high_volume_stream_respects_backpressure_and_ctrl_c_interrupts_quickly() {
    let known_hosts = Arc::new(MemoryKnownHostsStore::new());
    let prompter = Arc::new(RecordingPrompter::new(
        HostKeyDecision::AcceptOnce,
        HostKeyDecision::Reject,
    ));
    let (tx, mut rx) = mpsc::unbounded_channel();
    let mut cfg = ConnectConfig::new(
        "127.0.0.1",
        2221,
        "testuser",
        AuthMethod::Password(Zeroizing::new("testpass".to_string())),
    );
    cfg.backpressure = BackpressureConfig {
        flush_interval_ms: 16,
        max_batch_bytes: 32 * 1024,
        high_watermark_bytes: 128 * 1024,
        low_watermark_bytes: 32 * 1024,
    };

    let session = SshSession::connect(cfg, known_hosts, prompter, tx)
        .await
        .expect("connect ok");

    // Wait for initial shell prompt readiness
    session.send_input(b"echo READY_BP\n".to_vec()).unwrap();
    read_until_contains(&mut rx, &session, "READY_BP", Duration::from_secs(5)).await;

    // Trigger massive continuous output (~3.5MB) and deliberately STOP acking
    session.send_input(b"seq 1 500000\n".to_vec()).unwrap();

    // Receive chunks WITHOUT acking until high watermark pauses the reader
    let mut received_before_pause = 0usize;
    let pause_deadline = tokio::time::Instant::now() + Duration::from_secs(3);
    while tokio::time::Instant::now() < pause_deadline {
        match tokio::time::timeout(Duration::from_millis(120), rx.recv()).await {
            Ok(Some(SessionEvent::Output { data, .. })) => {
                received_before_pause += data.len();
            }
            Ok(Some(_)) => {}
            Ok(None) => break,
            Err(_) => {
                if session.unacked_bytes() >= 128 * 1024 {
                    break;
                }
            }
        }
    }

    assert!(
        received_before_pause >= 128 * 1024,
        "expected backpressure to engage at >=128KB, got {received_before_pause}"
    );
    // Bounded memory: unacked bytes should not blow up unboundedly past high_watermark + 1 batch
    assert!(
        session.unacked_bytes() <= 256 * 1024,
        "unacked bytes should be bounded by backpressure, got {}",
        session.unacked_bytes()
    );

    // Send Ctrl+C on independent write path even while reader is paused!
    let ctrl_c_start = Instant::now();
    session.send_input(vec![0x03]).expect("send Ctrl+C");

    // Resume acking and confirm prompt responds within 1 second
    session.ack_output(session.unacked_bytes());
    session
        .send_input(b"echo CTRL_C_INTERRUPTED_OK\n".to_vec())
        .unwrap();

    read_until_contains(
        &mut rx,
        &session,
        "CTRL_C_INTERRUPTED_OK",
        Duration::from_secs(2),
    )
    .await;

    let elapsed = ctrl_c_start.elapsed();
    assert!(
        elapsed < Duration::from_secs(1),
        "Ctrl+C interrupt and prompt recovery took {:?}, expected < 1s",
        elapsed
    );

    session.disconnect().unwrap();
}

#[tokio::test]
async fn proxy_jump_through_bastion_verifies_every_hop_and_runs_pty() {
    let known_hosts = Arc::new(MemoryKnownHostsStore::new());
    let prompter = Arc::new(RecordingPrompter::new(
        HostKeyDecision::AcceptAndSave,
        HostKeyDecision::Reject,
    ));

    let (tx, mut rx) = mpsc::unbounded_channel();
    // Target `ssh-nosftp:22` is only reachable via the internal Docker network through `127.0.0.1:2221`
    let mut cfg = ConnectConfig::new(
        "ssh-nosftp",
        22,
        "testuser",
        AuthMethod::Password(Zeroizing::new("testpass".to_string())),
    );
    cfg.jump_chain.push(JumpHopConfig {
        hostname: "127.0.0.1".into(),
        port: 2221,
        username: "testuser".into(),
        auth: AuthMethod::Password(Zeroizing::new("testpass".to_string())),
        proxy: None,
        keepalive_interval_secs: 30,
        connect_timeout_secs: 10,
    });

    let session = SshSession::connect(cfg, known_hosts, prompter.clone(), tx)
        .await
        .expect("ProxyJump connect via bastion should succeed");

    // Both bastion (127.0.0.1:2221) and internal target (ssh-nosftp:22) MUST be host-key verified!
    let challenges = prompter.take_challenges();
    assert_eq!(challenges.len(), 2);
    assert_eq!(challenges[0].hostname, "127.0.0.1");
    assert_eq!(challenges[0].port, 2221);
    assert_eq!(challenges[1].hostname, "ssh-nosftp");
    assert_eq!(challenges[1].port, 22);

    session
        .send_input(b"echo PROXY_JUMP_VERIFIED_OK\n".to_vec())
        .unwrap();
    read_until_contains(
        &mut rx,
        &session,
        "PROXY_JUMP_VERIFIED_OK",
        Duration::from_secs(5),
    )
    .await;

    session.disconnect().unwrap();
}

#[tokio::test]
async fn live_server_telemetry_collects_cpu_memory_disk_and_running_services() {
    let known_hosts = Arc::new(MemoryKnownHostsStore::new());
    let prompter = Arc::new(RecordingPrompter::new(
        HostKeyDecision::AcceptOnce,
        HostKeyDecision::Reject,
    ));
    let (tx, _rx) = mpsc::unbounded_channel();
    let session = SshSession::connect(
        ConnectConfig::new(
            "127.0.0.1",
            2221,
            "testuser",
            AuthMethod::Password(Zeroizing::new("testpass".to_string())),
        ),
        known_hosts,
        prompter,
        tx,
    )
    .await
    .expect("connect ok");

    let sampler = ssh_core::telemetry::TelemetrySampler::new();
    let first = sampler
        .collect(&session)
        .await
        .expect("first telemetry sample should succeed");
    assert!(first.mem_total_bytes > 0);
    assert!(first.cpu_cores >= 1);
    assert!(!first.disks.is_empty(), "root disk metric should be reported");
    assert_eq!(first.disks[0].mount, "/");
    assert!(
        first.services.iter().any(|s| s.name.contains("sshd")),
        "running services should include sshd, got: {:?}",
        first.services
    );

    tokio::time::sleep(Duration::from_millis(250)).await;
    let second = sampler
        .collect(&session)
        .await
        .expect("second telemetry sample should succeed");
    if let Some(cpu) = second.cpu_percent {
        assert!((0.0..=100.0).contains(&cpu));
    }
    assert!(second.net_rx_bps.is_some());
    assert!(second.net_tx_bps.is_some());

    session.disconnect().unwrap();
}

#[tokio::test]
async fn port_forwarding_local_and_dynamic_socks5_tunnel_to_internal_host() {
    use ssh_core::ssh::{
        PortForwardKind, PortForwardManager, ProxyKind, ResolvedProxy, StartPortForwardSpec,
    };
    use tokio::io::AsyncReadExt;

    let known_hosts = Arc::new(MemoryKnownHostsStore::new());
    let prompter = Arc::new(RecordingPrompter::new(
        HostKeyDecision::AcceptOnce,
        HostKeyDecision::Reject,
    ));
    let (tx, _rx) = mpsc::unbounded_channel();
    let bastion = SshSession::connect(
        ConnectConfig::new(
            "127.0.0.1",
            2221,
            "testuser",
            AuthMethod::Password(Zeroizing::new("testpass".to_string())),
        ),
        known_hosts.clone(),
        prompter.clone(),
        tx,
    )
    .await
    .expect("bastion connect ok");

    let manager = PortForwardManager::new(bastion.ssh_handle(), bastion.remote_forwards());

    // 1. Local port forward (-L): 127.0.0.1:0 -> ssh-nosftp:22 (internal Docker container)
    let local_info = manager
        .start(StartPortForwardSpec {
            rule_id: None,
            name: "Local to ssh-nosftp".into(),
            kind: PortForwardKind::Local,
            bind_host: "127.0.0.1".into(),
            bind_port: 0,
            target_host: "ssh-nosftp".into(),
            target_port: 22,
        })
        .await
        .expect("start -L forward ok");
    assert!(local_info.bind_port > 0);

    let mut raw = tokio::net::TcpStream::connect(("127.0.0.1", local_info.bind_port))
        .await
        .expect("connect to local forwarded port ok");
    let mut banner = [0u8; 32];
    let n = tokio::time::timeout(Duration::from_secs(5), raw.read(&mut banner))
        .await
        .expect("read banner timed out")
        .expect("read banner ok");
    let banner_str = String::from_utf8_lossy(&banner[..n]);
    assert!(
        banner_str.starts_with("SSH-2.0-"),
        "expected SSH banner through -L tunnel, got: {banner_str:?}"
    );
    drop(raw);

    let active_after_local = manager.list_active().await;
    assert_eq!(active_after_local.len(), 1);
    assert!(active_after_local[0].total_connections >= 1);
    assert!(manager.stop(&local_info.forward_id).await.unwrap());

    // 2. Dynamic SOCKS5 (-D) + SshSession connecting through ConnectConfig.proxy!
    let dyn_info = manager
        .start(StartPortForwardSpec {
            rule_id: None,
            name: "Dynamic SOCKS5".into(),
            kind: PortForwardKind::Dynamic,
            bind_host: "127.0.0.1".into(),
            bind_port: 0,
            target_host: String::new(),
            target_port: 0,
        })
        .await
        .expect("start -D dynamic forward ok");
    assert!(dyn_info.bind_port > 0);

    let (tx2, mut rx2) = mpsc::unbounded_channel();
    let mut proxied_cfg = ConnectConfig::new(
        "ssh-nosftp",
        22,
        "testuser",
        AuthMethod::Password(Zeroizing::new("testpass".to_string())),
    );
    proxied_cfg.proxy = Some(ResolvedProxy {
        kind: ProxyKind::Socks5,
        host: "127.0.0.1".into(),
        port: dyn_info.bind_port,
        username: None,
        password: None,
    });

    let proxied = SshSession::connect(proxied_cfg, known_hosts, prompter, tx2)
        .await
        .expect("SSH session through -D SOCKS5 proxy should succeed");

    proxied
        .send_input(b"echo SOCKS5_DYNAMIC_TUNNEL_OK\n".to_vec())
        .unwrap();
    read_until_contains(
        &mut rx2,
        &proxied,
        "SOCKS5_DYNAMIC_TUNNEL_OK",
        Duration::from_secs(5),
    )
    .await;

    proxied.disconnect().unwrap();
    manager.stop_all().await;
    assert!(manager.list_active().await.is_empty());
    bastion.disconnect().unwrap();
}
