use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use ssh_core::db::{Database, SqliteKnownHostsStore};
use ssh_core::error::CoreError;
use ssh_core::history::HistoryIndex;
use ssh_core::secret::{HybridSecretStore, SecretStore};
use ssh_core::sftp::DualSftpClient;
use ssh_core::ssh::{HostKeyDecision, KnownHostsStore, SshSession};
use ssh_core::telemetry::TelemetrySampler;
use tokio::sync::{oneshot, RwLock};

pub struct ManagedSession {
    pub ssh: Arc<SshSession>,
    pub sftp: Arc<DualSftpClient>,
    pub telemetry: Arc<TelemetrySampler>,
}

impl ManagedSession {
    pub fn new(ssh: Arc<SshSession>) -> Self {
        let sftp = Arc::new(DualSftpClient::new(ssh.ssh_handle()));
        let telemetry = Arc::new(TelemetrySampler::new());
        Self {
            ssh,
            sftp,
            telemetry,
        }
    }
}

pub struct AppState {
    pub db: Database,
    pub known_hosts: Arc<dyn KnownHostsStore>,
    pub secrets: Arc<dyn SecretStore>,
    pub history_index: Arc<HistoryIndex>,
    pub sessions: Arc<RwLock<HashMap<String, Arc<ManagedSession>>>>,
    pub pending_hostkey_challenges: Arc<RwLock<HashMap<String, oneshot::Sender<HostKeyDecision>>>>,
    pub active_transfers: Arc<RwLock<HashMap<String, Arc<AtomicBool>>>>,
}

impl AppState {
    pub fn initialize(data_dir: &Path) -> Result<Self, CoreError> {
        std::fs::create_dir_all(data_dir)?;
        let db = Database::open(data_dir.join("termpulse.sqlite"))?;
        let known_hosts: Arc<dyn KnownHostsStore> = Arc::new(SqliteKnownHostsStore::new(db.clone()));

        let vault_path = data_dir.join("vault.enc");
        let fallback_key = format!("termpulse-local-fallback-{}", data_dir.to_string_lossy());
        let secrets: Arc<dyn SecretStore> =
            Arc::new(HybridSecretStore::open(vault_path, fallback_key)?);

        let history_index = Arc::new(HistoryIndex::new());
        history_index.reload_from_db(&db)?;

        Ok(Self {
            db,
            known_hosts,
            secrets,
            history_index,
            sessions: Arc::new(RwLock::new(HashMap::new())),
            pending_hostkey_challenges: Arc::new(RwLock::new(HashMap::new())),
            active_transfers: Arc::new(RwLock::new(HashMap::new())),
        })
    }
}
