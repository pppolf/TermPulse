use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use ssh_core::db::{Database, SqliteKnownHostsStore};
use ssh_core::error::CoreError;
use ssh_core::history::HistoryIndex;
use ssh_core::secret::HybridSecretStore;
use ssh_core::sftp::{DualSftpClient, TransferSignal};
use ssh_core::ssh::{HostKeyDecision, KnownHostsStore, PortForwardManager, SshSession};
use ssh_core::telemetry::TelemetrySampler;
use tokio::sync::{oneshot, RwLock};
use zeroize::Zeroizing;

pub struct ManagedSession {
    pub ssh: Arc<SshSession>,
    pub sftp: Arc<DualSftpClient>,
    pub telemetry: Arc<TelemetrySampler>,
    pub forwards: Arc<PortForwardManager>,
}

impl ManagedSession {
    pub fn new(ssh: Arc<SshSession>) -> Self {
        let sftp = Arc::new(DualSftpClient::new(ssh.ssh_handle()));
        let telemetry = Arc::new(TelemetrySampler::new());
        let forwards = Arc::new(PortForwardManager::new(
            ssh.ssh_handle(),
            ssh.remote_forwards(),
        ));
        Self {
            ssh,
            sftp,
            telemetry,
            forwards,
        }
    }
}

pub type AuthChallengeReply = Option<Vec<Zeroizing<String>>>;

#[derive(Clone)]
pub struct ActiveTransferControl {
    pub signal: Arc<TransferSignal>,
    pub dir_cancel: Arc<AtomicBool>,
}

pub struct AppState {
    pub db: Database,
    pub known_hosts: Arc<dyn KnownHostsStore>,
    pub secrets: Arc<HybridSecretStore>,
    pub history_index: Arc<HistoryIndex>,
    pub sessions: Arc<RwLock<HashMap<String, Arc<ManagedSession>>>>,
    pub pending_hostkey_challenges: Arc<RwLock<HashMap<String, oneshot::Sender<HostKeyDecision>>>>,
    pub pending_auth_challenges:
        Arc<RwLock<HashMap<String, oneshot::Sender<AuthChallengeReply>>>>,
    pub active_transfers: Arc<RwLock<HashMap<String, ActiveTransferControl>>>,
}

impl AppState {
    pub fn initialize(data_dir: &Path) -> Result<Self, CoreError> {
        std::fs::create_dir_all(data_dir)?;
        let db = Database::open(data_dir.join("termpulse.sqlite"))?;
        let known_hosts: Arc<dyn KnownHostsStore> = Arc::new(SqliteKnownHostsStore::new(db.clone()));

        let vault_path = data_dir.join("vault.enc");
        // Legacy key is ONLY checked if a v1.0.0 fallback vault already exists on disk;
        // brand-new fallback vaults require a user-chosen master passphrase.
        let legacy_fallback_key = format!("termpulse-local-fallback-{}", data_dir.to_string_lossy());
        let secrets = Arc::new(HybridSecretStore::open(vault_path, legacy_fallback_key)?);

        // Apply persisted vault idle auto-lock preference if configured (defaults to 15 min)
        if let Ok(Some(raw_prefs)) = db.get_setting("app_preferences_v1") {
            if let Ok(val) = serde_json::from_str::<serde_json::Value>(&raw_prefs) {
                if let Some(mins) = val.get("vaultAutoLockMinutes").and_then(|v| v.as_u64()) {
                    let _ = secrets.set_fallback_idle_timeout_minutes(mins.min(1440) as u32);
                }
            }
        }

        let history_index = Arc::new(HistoryIndex::new());
        history_index.reload_from_db(&db)?;

        Ok(Self {
            db,
            known_hosts,
            secrets,
            history_index,
            sessions: Arc::new(RwLock::new(HashMap::new())),
            pending_hostkey_challenges: Arc::new(RwLock::new(HashMap::new())),
            pending_auth_challenges: Arc::new(RwLock::new(HashMap::new())),
            active_transfers: Arc::new(RwLock::new(HashMap::new())),
        })
    }
}
