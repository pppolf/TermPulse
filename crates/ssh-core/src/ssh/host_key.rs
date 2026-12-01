use std::collections::HashMap;
use std::future::Future;
use std::pin::Pin;
use std::sync::RwLock;

use serde::{Deserialize, Serialize};

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostKeyRecord {
    pub hostname: String,
    pub port: u16,
    pub key_type: String,
    pub fingerprint_sha256: String,
    pub public_key_openssh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostKeyStatus {
    New,
    Changed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HostKeyChallenge {
    pub hostname: String,
    pub port: u16,
    pub key_type: String,
    pub status: HostKeyStatus,
    pub new_fingerprint: String,
    pub old_fingerprint: Option<String>,
    pub public_key_openssh: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HostKeyDecision {
    AcceptAndSave,
    AcceptOnce,
    Reject,
}

/// Persistent or in-memory store for known host keys (TOFU verification).
pub trait KnownHostsStore: Send + Sync {
    fn lookup(&self, hostname: &str, port: u16, key_type: &str) -> Option<HostKeyRecord>;
    fn upsert(&self, record: HostKeyRecord);
}

/// Interactive or policy-driven host key confirmation handler invoked BEFORE authentication.
pub trait HostKeyPrompter: Send + Sync {
    fn verify(&self, challenge: HostKeyChallenge) -> BoxFuture<'_, HostKeyDecision>;
}

/// Thread-safe in-memory KnownHosts store used in Phase 1 prototype and tests.
/// Phase 2 replaces this with a SQLite-backed implementation of `KnownHostsStore`.
#[derive(Debug, Default)]
pub struct MemoryKnownHostsStore {
    entries: RwLock<HashMap<(String, u16, String), HostKeyRecord>>,
}

impl MemoryKnownHostsStore {
    pub fn new() -> Self {
        Self::default()
    }
}

impl KnownHostsStore for MemoryKnownHostsStore {
    fn lookup(&self, hostname: &str, port: u16, key_type: &str) -> Option<HostKeyRecord> {
        let guard = self.entries.read().ok()?;
        guard
            .get(&(hostname.to_string(), port, key_type.to_string()))
            .cloned()
    }

    fn upsert(&self, record: HostKeyRecord) {
        if let Ok(mut guard) = self.entries.write() {
            guard.insert(
                (
                    record.hostname.clone(),
                    record.port,
                    record.key_type.clone(),
                ),
                record,
            );
        }
    }
}
