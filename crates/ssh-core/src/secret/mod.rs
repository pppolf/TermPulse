use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::Serialize;
use zeroize::Zeroizing;

use crate::crypto::{decrypt_with_passphrase, encrypt_with_passphrase, EncryptedEnvelope};
use crate::error::CoreError;

const KEYRING_SERVICE: &str = "com.pppolf.termpulse";
#[cfg(not(target_os = "android"))]
const KEYRING_PROBE_USER: &str = "__termpulse_keyring_probe__";
const MIN_VAULT_PASSPHRASE_LEN: usize = 10;
/// Default idle auto-lock timeout for the fallback encrypted vault (15 minutes per DEVELOPMENT_PLAN §3.2).
pub const DEFAULT_VAULT_IDLE_TIMEOUT_MINUTES: u32 = 15;
const MAX_VAULT_IDLE_TIMEOUT_MINUTES: u32 = 1440;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct VaultStatus {
    pub backend: &'static str,
    pub os_keyring_available: bool,
    pub using_fallback: bool,
    pub vault_exists: bool,
    pub unlocked: bool,
    pub legacy_key_detected: bool,
    pub idle_timeout_minutes: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vault_entry_count: Option<usize>,
}

/// Abstract secure credential store. Raw passwords, private keys, and passphrases
/// live here (referenced only by `secret_ref` from SQLite).
pub trait SecretStore: Send + Sync {
    fn set(&self, secret_ref: &str, secret: &[u8]) -> Result<(), CoreError>;
    fn get(&self, secret_ref: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CoreError>;
    fn delete(&self, secret_ref: &str) -> Result<(), CoreError>;
    fn backend_name(&self) -> &'static str;
    fn is_available(&self) -> bool {
        true
    }
}

/// OS-native secure storage via `keyring` (Windows Credential Manager, macOS/iOS Keychain,
/// Linux Secret Service). On Android, `is_available()` returns `false` unless a native
/// Android Keystore bridge is injected into `HybridSecretStore`.
pub struct KeyringSecretStore {
    #[cfg_attr(target_os = "android", allow(dead_code))]
    service: String,
}

impl Default for KeyringSecretStore {
    fn default() -> Self {
        Self {
            service: KEYRING_SERVICE.to_string(),
        }
    }
}

impl KeyringSecretStore {
    /// Non-destructively probes whether the OS keyring daemon/service is reachable.
    pub fn is_available(&self) -> bool {
        #[cfg(not(target_os = "android"))]
        {
            let Ok(entry) = keyring::Entry::new(&self.service, KEYRING_PROBE_USER) else {
                return false;
            };
            matches!(entry.get_password(), Ok(_) | Err(keyring::Error::NoEntry))
        }
        #[cfg(target_os = "android")]
        {
            false
        }
    }
}

impl SecretStore for KeyringSecretStore {
    fn set(&self, secret_ref: &str, secret: &[u8]) -> Result<(), CoreError> {
        #[cfg(not(target_os = "android"))]
        {
            let entry = keyring::Entry::new(&self.service, secret_ref)
                .map_err(|e| CoreError::SecretStore(e.to_string()))?;
            let encoded = Zeroizing::new(BASE64.encode(secret));
            entry
                .set_password(encoded.as_str())
                .map_err(|e| CoreError::SecretStore(e.to_string()))
        }
        #[cfg(target_os = "android")]
        {
            let _ = (secret_ref, secret);
            Err(CoreError::SecretStore(
                "OS keyring unavailable on Android; use encrypted vault or Keystore bridge".into(),
            ))
        }
    }

    fn get(&self, secret_ref: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CoreError> {
        #[cfg(not(target_os = "android"))]
        {
            let entry = keyring::Entry::new(&self.service, secret_ref)
                .map_err(|e| CoreError::SecretStore(e.to_string()))?;
            match entry.get_password() {
                Ok(encoded) => {
                    let encoded = Zeroizing::new(encoded);
                    let decoded = BASE64
                        .decode(encoded.as_str())
                        .map_err(|_| {
                            CoreError::SecretStore("stored secret encoding corrupted".into())
                        })?;
                    Ok(Some(Zeroizing::new(decoded)))
                }
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(err) => Err(CoreError::SecretStore(err.to_string())),
            }
        }
        #[cfg(target_os = "android")]
        {
            let _ = secret_ref;
            Err(CoreError::SecretStore(
                "OS keyring unavailable on Android; use encrypted vault or Keystore bridge".into(),
            ))
        }
    }

    fn delete(&self, secret_ref: &str) -> Result<(), CoreError> {
        #[cfg(not(target_os = "android"))]
        {
            let entry = keyring::Entry::new(&self.service, secret_ref)
                .map_err(|e| CoreError::SecretStore(e.to_string()))?;
            match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(err) => Err(CoreError::SecretStore(err.to_string())),
            }
        }
        #[cfg(target_os = "android")]
        {
            let _ = secret_ref;
            Ok(())
        }
    }

    fn backend_name(&self) -> &'static str {
        #[cfg(target_os = "ios")]
        {
            "ios-keychain"
        }
        #[cfg(not(target_os = "ios"))]
        {
            "os-keyring"
        }
    }

    fn is_available(&self) -> bool {
        KeyringSecretStore::is_available(self)
    }
}

/// File-backed Argon2id + AES-256-GCM encrypted vault used as automatic fallback when
/// OS keyring is unavailable (e.g. headless/minimal Linux desktop) and in tests.
pub struct EncryptedVaultSecretStore {
    vault_path: PathBuf,
    master_passphrase: Zeroizing<String>,
    cache: RwLock<HashMap<String, Zeroizing<Vec<u8>>>>,
}

impl EncryptedVaultSecretStore {
    pub fn open(vault_path: impl AsRef<Path>, master_passphrase: impl Into<String>) -> Result<Self, CoreError> {
        let vault_path = vault_path.as_ref().to_path_buf();
        let master_passphrase = Zeroizing::new(master_passphrase.into());
        let mut map = HashMap::new();

        if vault_path.exists() {
            let raw = std::fs::read_to_string(&vault_path)?;
            let envelope: EncryptedEnvelope = serde_json::from_str(&raw)
                .map_err(|e| CoreError::SecretStore(format!("corrupt vault file: {e}")))?;
            let plain = decrypt_with_passphrase(&envelope, master_passphrase.as_str())?;
            let parsed: HashMap<String, String> = serde_json::from_slice(&plain)
                .map_err(|e| CoreError::SecretStore(format!("corrupt vault payload: {e}")))?;
            for (k, b64) in parsed {
                let bytes = BASE64
                    .decode(b64)
                    .map_err(|_| CoreError::SecretStore("corrupt entry in vault".into()))?;
                map.insert(k, Zeroizing::new(bytes));
            }
        }

        Ok(Self {
            vault_path,
            master_passphrase,
            cache: RwLock::new(map),
        })
    }

    fn persist(&self, map: &HashMap<String, Zeroizing<Vec<u8>>>) -> Result<(), CoreError> {
        let serializable: HashMap<&String, String> = map
            .iter()
            .map(|(k, v)| (k, BASE64.encode(v.as_slice())))
            .collect();
        let plain = Zeroizing::new(
            serde_json::to_vec(&serializable)
                .map_err(|e| CoreError::SecretStore(e.to_string()))?,
        );
        let envelope = encrypt_with_passphrase(&plain, self.master_passphrase.as_str())?;
        let json = serde_json::to_string_pretty(&envelope)
            .map_err(|e| CoreError::SecretStore(e.to_string()))?;

        if let Some(parent) = self.vault_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let tmp = self.vault_path.with_extension("enc.tmp");
        std::fs::write(&tmp, json)?;
        if self.vault_path.exists() {
            std::fs::remove_file(&self.vault_path)?;
        }
        std::fs::rename(&tmp, &self.vault_path)?;
        Ok(())
    }
}

impl SecretStore for EncryptedVaultSecretStore {
    fn set(&self, secret_ref: &str, secret: &[u8]) -> Result<(), CoreError> {
        let mut guard = self
            .cache
            .write()
            .map_err(|_| CoreError::SecretStore("vault lock poisoned".into()))?;
        guard.insert(secret_ref.to_string(), Zeroizing::new(secret.to_vec()));
        self.persist(&guard)
    }

    fn get(&self, secret_ref: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CoreError> {
        let guard = self
            .cache
            .read()
            .map_err(|_| CoreError::SecretStore("vault lock poisoned".into()))?;
        Ok(guard.get(secret_ref).cloned())
    }

    fn delete(&self, secret_ref: &str) -> Result<(), CoreError> {
        let mut guard = self
            .cache
            .write()
            .map_err(|_| CoreError::SecretStore("vault lock poisoned".into()))?;
        guard.remove(secret_ref);
        self.persist(&guard)
    }

    fn backend_name(&self) -> &'static str {
        "encrypted-vault"
    }
}

fn load_vault_entries(
    vault_path: &Path,
    passphrase: &str,
) -> Result<HashMap<String, Zeroizing<Vec<u8>>>, CoreError> {
    let raw = std::fs::read_to_string(vault_path)?;
    let envelope: EncryptedEnvelope = serde_json::from_str(&raw)
        .map_err(|e| CoreError::SecretStore(format!("corrupt vault file: {e}")))?;
    let plain = decrypt_with_passphrase(&envelope, passphrase)?;
    let parsed: HashMap<String, String> = serde_json::from_slice(&plain)
        .map_err(|e| CoreError::SecretStore(format!("corrupt vault payload: {e}")))?;
    let mut map = HashMap::with_capacity(parsed.len());
    for (k, b64) in parsed {
        let bytes = BASE64
            .decode(b64)
            .map_err(|_| CoreError::SecretStore("corrupt entry in vault".into()))?;
        map.insert(k, Zeroizing::new(bytes));
    }
    Ok(map)
}

fn persist_vault_entries(
    vault_path: &Path,
    passphrase: &str,
    map: &HashMap<String, Zeroizing<Vec<u8>>>,
) -> Result<(), CoreError> {
    let serializable: HashMap<&String, String> = map
        .iter()
        .map(|(k, v)| (k, BASE64.encode(v.as_slice())))
        .collect();
    let plain = Zeroizing::new(
        serde_json::to_vec(&serializable)
            .map_err(|e| CoreError::SecretStore(e.to_string()))?,
    );
    let envelope = encrypt_with_passphrase(&plain, passphrase)?;
    let json = serde_json::to_string_pretty(&envelope)
        .map_err(|e| CoreError::SecretStore(e.to_string()))?;

    if let Some(parent) = vault_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let tmp = vault_path.with_extension("enc.tmp");
    std::fs::write(&tmp, json)?;
    if vault_path.exists() {
        std::fs::remove_file(vault_path)?;
    }
    std::fs::rename(&tmp, vault_path)?;
    Ok(())
}

struct UnlockedVault {
    master_passphrase: Zeroizing<String>,
    entries: HashMap<String, Zeroizing<Vec<u8>>>,
}

struct ManagedVaultState {
    unlocked: Option<UnlockedVault>,
    legacy_key_detected: bool,
}

/// Lockable file-backed Argon2id + AES-256-GCM encrypted vault protected by a user-chosen
/// master passphrase. Never silently creates a new vault with a hardcoded fallback key.
pub struct ManagedVaultSecretStore {
    vault_path: PathBuf,
    inner: RwLock<ManagedVaultState>,
    created_at: Instant,
    last_activity_ms: AtomicU64,
    idle_timeout_ms: AtomicU64,
}

impl ManagedVaultSecretStore {
    /// Initializes the vault manager. If a legacy v1.0.0 `vault.enc` created with `legacy_key`
    /// already exists on disk, it is detected and loaded in migration mode so existing credentials
    /// remain accessible while prompting the user to set a real master passphrase.
    pub fn open(vault_path: impl AsRef<Path>, legacy_key: Option<String>) -> Self {
        let vault_path = vault_path.as_ref().to_path_buf();
        let mut unlocked = None;
        let mut legacy_key_detected = false;

        if vault_path.exists() {
            if let Some(lk) = legacy_key.filter(|k| !k.is_empty()) {
                if let Ok(entries) = load_vault_entries(&vault_path, &lk) {
                    unlocked = Some(UnlockedVault {
                        master_passphrase: Zeroizing::new(lk),
                        entries,
                    });
                    legacy_key_detected = true;
                }
            }
        }

        Self {
            vault_path,
            inner: RwLock::new(ManagedVaultState {
                unlocked,
                legacy_key_detected,
            }),
            created_at: Instant::now(),
            last_activity_ms: AtomicU64::new(0),
            idle_timeout_ms: AtomicU64::new(
                u64::from(DEFAULT_VAULT_IDLE_TIMEOUT_MINUTES) * 60 * 1000,
            ),
        }
    }

    fn now_ms(&self) -> u64 {
        u64::try_from(self.created_at.elapsed().as_millis()).unwrap_or(u64::MAX)
    }

    fn touch_activity(&self) {
        self.last_activity_ms.store(self.now_ms(), Ordering::Release);
    }

    /// Configures idle auto-lock duration. Passing `Duration::ZERO` disables idle auto-lock.
    pub fn set_idle_timeout(&self, timeout: Duration) {
        let ms = u64::try_from(timeout.as_millis()).unwrap_or(u64::MAX);
        self.idle_timeout_ms.store(ms, Ordering::Release);
        self.expire_if_idle();
    }

    pub fn idle_timeout_minutes(&self) -> u32 {
        let ms = self.idle_timeout_ms.load(Ordering::Acquire);
        u32::try_from(ms / 60_000).unwrap_or(MAX_VAULT_IDLE_TIMEOUT_MINUTES)
    }

    /// Automatically locks and wipes in-memory secrets when the vault has been idle
    /// longer than the configured timeout (skipped for unmigrated legacy vaults).
    pub fn expire_if_idle(&self) -> bool {
        let timeout_ms = self.idle_timeout_ms.load(Ordering::Acquire);
        if timeout_ms == 0 {
            return false;
        }
        let now = self.now_ms();
        let last = self.last_activity_ms.load(Ordering::Acquire);
        if now.saturating_sub(last) < timeout_ms {
            return false;
        }
        if let Ok(mut guard) = self.inner.write() {
            if guard.unlocked.is_some() && !guard.legacy_key_detected {
                let cur = self.now_ms();
                let refreshed = self.last_activity_ms.load(Ordering::Acquire);
                if cur.saturating_sub(refreshed) >= timeout_ms {
                    guard.unlocked = None;
                    return true;
                }
            }
        }
        false
    }

    pub fn vault_exists(&self) -> bool {
        self.vault_path.exists()
    }

    pub fn is_unlocked(&self) -> bool {
        self.expire_if_idle();
        self.inner
            .read()
            .map(|g| g.unlocked.is_some())
            .unwrap_or(false)
    }

    pub fn is_legacy_detected(&self) -> bool {
        self.inner
            .read()
            .map(|g| g.legacy_key_detected)
            .unwrap_or(false)
    }

    pub fn entry_count(&self) -> Option<usize> {
        self.expire_if_idle();
        self.inner
            .read()
            .ok()
            .and_then(|g| g.unlocked.as_ref().map(|u| u.entries.len()))
    }

    /// Creates a brand-new encrypted vault protected by `passphrase` and unlocks it.
    pub fn setup_passphrase(&self, passphrase: &str) -> Result<(), CoreError> {
        if passphrase.chars().count() < MIN_VAULT_PASSPHRASE_LEN {
            return Err(CoreError::InvalidArgument(format!(
                "master passphrase must be at least {MIN_VAULT_PASSPHRASE_LEN} characters"
            )));
        }
        let mut guard = self
            .inner
            .write()
            .map_err(|_| CoreError::SecretStore("vault lock poisoned".into()))?;
        if self.vault_path.exists() {
            return Err(CoreError::InvalidArgument(
                "encrypted vault already exists; unlock or change passphrase instead".into(),
            ));
        }
        let entries = HashMap::new();
        persist_vault_entries(&self.vault_path, passphrase, &entries)?;
        guard.unlocked = Some(UnlockedVault {
            master_passphrase: Zeroizing::new(passphrase.to_string()),
            entries,
        });
        guard.legacy_key_detected = false;
        self.touch_activity();
        Ok(())
    }

    /// Decrypts an existing `vault.enc` into memory using `passphrase`.
    pub fn unlock(&self, passphrase: &str) -> Result<(), CoreError> {
        if !self.vault_path.exists() {
            return Err(CoreError::InvalidArgument(
                "encrypted vault does not exist yet; create a master passphrase first".into(),
            ));
        }
        let entries = load_vault_entries(&self.vault_path, passphrase)?;
        let mut guard = self
            .inner
            .write()
            .map_err(|_| CoreError::SecretStore("vault lock poisoned".into()))?;
        guard.unlocked = Some(UnlockedVault {
            master_passphrase: Zeroizing::new(passphrase.to_string()),
            entries,
        });
        guard.legacy_key_detected = false;
        self.touch_activity();
        Ok(())
    }

    /// Wipes decrypted secrets and master passphrase from memory.
    pub fn lock(&self) {
        if let Ok(mut guard) = self.inner.write() {
            guard.unlocked = None;
        }
    }

    /// Re-encrypts the vault with `new_passphrase`. When migrating from a legacy automatic key,
    /// `old_passphrase` may be omitted.
    pub fn change_passphrase(
        &self,
        old_passphrase: Option<&str>,
        new_passphrase: &str,
    ) -> Result<(), CoreError> {
        if new_passphrase.chars().count() < MIN_VAULT_PASSPHRASE_LEN {
            return Err(CoreError::InvalidArgument(format!(
                "master passphrase must be at least {MIN_VAULT_PASSPHRASE_LEN} characters"
            )));
        }

        let mut guard = self
            .inner
            .write()
            .map_err(|_| CoreError::SecretStore("vault lock poisoned".into()))?;

        if !self.vault_path.exists() {
            let entries = HashMap::new();
            persist_vault_entries(&self.vault_path, new_passphrase, &entries)?;
            guard.unlocked = Some(UnlockedVault {
                master_passphrase: Zeroizing::new(new_passphrase.to_string()),
                entries,
            });
            guard.legacy_key_detected = false;
            self.touch_activity();
            return Ok(());
        }

        let entries = if guard.legacy_key_detected {
            if let Some(u) = guard.unlocked.as_ref() {
                u.entries.clone()
            } else {
                let old = old_passphrase.ok_or(CoreError::VaultLocked)?;
                load_vault_entries(&self.vault_path, old)?
            }
        } else {
            let old = old_passphrase.ok_or_else(|| {
                CoreError::InvalidArgument("current master passphrase is required".into())
            })?;
            if let Some(u) = guard.unlocked.as_ref() {
                if u.master_passphrase.as_str() != old {
                    return Err(CoreError::Crypto("invalid current master passphrase".into()));
                }
                u.entries.clone()
            } else {
                load_vault_entries(&self.vault_path, old)?
            }
        };

        persist_vault_entries(&self.vault_path, new_passphrase, &entries)?;
        guard.unlocked = Some(UnlockedVault {
            master_passphrase: Zeroizing::new(new_passphrase.to_string()),
            entries,
        });
        guard.legacy_key_detected = false;
        self.touch_activity();
        Ok(())
    }
}

impl SecretStore for ManagedVaultSecretStore {
    fn set(&self, secret_ref: &str, secret: &[u8]) -> Result<(), CoreError> {
        self.expire_if_idle();
        let mut guard = self
            .inner
            .write()
            .map_err(|_| CoreError::SecretStore("vault lock poisoned".into()))?;
        let unlocked = guard.unlocked.as_mut().ok_or(CoreError::VaultLocked)?;
        unlocked
            .entries
            .insert(secret_ref.to_string(), Zeroizing::new(secret.to_vec()));
        persist_vault_entries(
            &self.vault_path,
            unlocked.master_passphrase.as_str(),
            &unlocked.entries,
        )?;
        self.touch_activity();
        Ok(())
    }

    fn get(&self, secret_ref: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CoreError> {
        self.expire_if_idle();
        let guard = self
            .inner
            .read()
            .map_err(|_| CoreError::SecretStore("vault lock poisoned".into()))?;
        let unlocked = guard.unlocked.as_ref().ok_or(CoreError::VaultLocked)?;
        self.touch_activity();
        Ok(unlocked.entries.get(secret_ref).cloned())
    }

    fn delete(&self, secret_ref: &str) -> Result<(), CoreError> {
        self.expire_if_idle();
        let mut guard = self
            .inner
            .write()
            .map_err(|_| CoreError::SecretStore("vault lock poisoned".into()))?;
        let unlocked = guard.unlocked.as_mut().ok_or(CoreError::VaultLocked)?;
        if unlocked.entries.remove(secret_ref).is_some() {
            persist_vault_entries(
                &self.vault_path,
                unlocked.master_passphrase.as_str(),
                &unlocked.entries,
            )?;
        }
        self.touch_activity();
        Ok(())
    }

    fn backend_name(&self) -> &'static str {
        "encrypted-vault"
    }
}

/// Selects OS-native secure storage (Windows Credential Manager, macOS/iOS Keychain,
/// Linux Secret Service, or injected Android Keystore bridge) when available and healthy,
/// falling back to a user-passphrase-protected local Argon2id + AES-256-GCM encrypted vault.
pub struct HybridSecretStore {
    primary: Arc<dyn SecretStore>,
    fallback: ManagedVaultSecretStore,
    os_keyring_available: AtomicBool,
    using_fallback: AtomicBool,
}

impl HybridSecretStore {
    /// Opens a hybrid secret store. Probes OS keyring health; if unavailable (or if a fallback
    /// `vault.enc` already exists), exposes fallback vault lock/unlock controls.
    pub fn open(
        fallback_vault_path: impl AsRef<Path>,
        legacy_fallback_key: impl Into<String>,
    ) -> Result<Self, CoreError> {
        let keyring = KeyringSecretStore::default();
        let keyring_ok = keyring.is_available();
        Self::open_with_primary(
            Arc::new(keyring),
            keyring_ok,
            fallback_vault_path,
            legacy_fallback_key,
        )
    }

    /// Opens a hybrid secret store with an explicit native primary store (e.g. an Android
    /// Keystore bridge or custom test backend).
    pub fn open_with_primary(
        primary: Arc<dyn SecretStore>,
        primary_available: bool,
        fallback_vault_path: impl AsRef<Path>,
        legacy_fallback_key: impl Into<String>,
    ) -> Result<Self, CoreError> {
        let fallback =
            ManagedVaultSecretStore::open(fallback_vault_path, Some(legacy_fallback_key.into()));
        let using_fallback = !primary_available || fallback.vault_exists();
        Ok(Self {
            primary,
            fallback,
            os_keyring_available: AtomicBool::new(primary_available),
            using_fallback: AtomicBool::new(using_fallback),
        })
    }

    pub fn status(&self) -> VaultStatus {
        let os_ok = self.os_keyring_available.load(Ordering::Acquire);
        let fallback_active =
            self.using_fallback.load(Ordering::Acquire) || self.fallback.vault_exists();
        VaultStatus {
            backend: if fallback_active && !os_ok {
                "encrypted-vault"
            } else if fallback_active && os_ok {
                "hybrid-keyring-vault"
            } else {
                self.primary.backend_name()
            },
            os_keyring_available: os_ok,
            using_fallback: fallback_active,
            vault_exists: self.fallback.vault_exists(),
            unlocked: !fallback_active || self.fallback.is_unlocked(),
            legacy_key_detected: self.fallback.is_legacy_detected(),
            idle_timeout_minutes: self.fallback.idle_timeout_minutes(),
            vault_entry_count: if fallback_active {
                self.fallback.entry_count()
            } else {
                None
            },
        }
    }

    pub fn set_fallback_idle_timeout_minutes(&self, minutes: u32) -> VaultStatus {
        let clamped = minutes.min(MAX_VAULT_IDLE_TIMEOUT_MINUTES);
        self.fallback
            .set_idle_timeout(Duration::from_secs(u64::from(clamped) * 60));
        self.status()
    }

    pub fn setup_fallback_passphrase(&self, passphrase: &str) -> Result<VaultStatus, CoreError> {
        self.fallback.setup_passphrase(passphrase)?;
        self.using_fallback.store(true, Ordering::Release);
        Ok(self.status())
    }

    pub fn unlock_fallback(&self, passphrase: &str) -> Result<VaultStatus, CoreError> {
        self.fallback.unlock(passphrase)?;
        Ok(self.status())
    }

    pub fn change_fallback_passphrase(
        &self,
        old_passphrase: Option<&str>,
        new_passphrase: &str,
    ) -> Result<VaultStatus, CoreError> {
        self.fallback
            .change_passphrase(old_passphrase, new_passphrase)?;
        self.using_fallback.store(true, Ordering::Release);
        Ok(self.status())
    }

    pub fn lock_fallback(&self) -> VaultStatus {
        self.fallback.lock();
        self.status()
    }
}

impl SecretStore for HybridSecretStore {
    fn set(&self, secret_ref: &str, secret: &[u8]) -> Result<(), CoreError> {
        if self.os_keyring_available.load(Ordering::Acquire) {
            if self.primary.set(secret_ref, secret).is_ok() {
                // Remove any stale fallback copy so both stores never diverge for the same key.
                if self.fallback.vault_exists() && self.fallback.is_unlocked() {
                    let _ = self.fallback.delete(secret_ref);
                }
                return Ok(());
            }
            // Only mark OS keyring unavailable if the keyring service itself is unreachable;
            // single-entry failures (e.g. Windows Credential Manager 2560-byte blob limit for
            // RSA-4096 keys) should fall back for that entry without disabling keyring globally.
            if !self.primary.is_available() {
                self.os_keyring_available.store(false, Ordering::Release);
            }
            self.using_fallback.store(true, Ordering::Release);
            self.fallback.set(secret_ref, secret)?;
            // Clean up any older entry in primary so subsequent `get()` reads the new fallback secret.
            let _ = self.primary.delete(secret_ref);
            return Ok(());
        }
        self.fallback.set(secret_ref, secret)
    }

    fn get(&self, secret_ref: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CoreError> {
        if self.os_keyring_available.load(Ordering::Acquire) {
            match self.primary.get(secret_ref) {
                Ok(Some(val)) => return Ok(Some(val)),
                Ok(None) if !self.fallback.vault_exists() => return Ok(None),
                Ok(None) => {}
                Err(_) => {
                    if !self.primary.is_available() {
                        self.os_keyring_available.store(false, Ordering::Release);
                    }
                    self.using_fallback.store(true, Ordering::Release);
                }
            }
        }
        if !self.fallback.vault_exists() && !self.using_fallback.load(Ordering::Acquire) {
            return Ok(None);
        }
        self.fallback.get(secret_ref)
    }

    fn delete(&self, secret_ref: &str) -> Result<(), CoreError> {
        let _ = self.primary.delete(secret_ref);
        if self.fallback.vault_exists() {
            return self.fallback.delete(secret_ref);
        }
        Ok(())
    }

    fn backend_name(&self) -> &'static str {
        let os_ok = self.os_keyring_available.load(Ordering::Acquire);
        let fallback_active =
            self.using_fallback.load(Ordering::Acquire) || self.fallback.vault_exists();
        if fallback_active && !os_ok {
            "encrypted-vault"
        } else if fallback_active && os_ok {
            "hybrid-keyring-vault"
        } else {
            self.primary.backend_name()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypted_vault_persists_reopens_and_rejects_wrong_master_key() {
        let dir = std::env::temp_dir().join(format!("sshwork-vault-test-{}", uuid::Uuid::new_v4()));
        let path = dir.join("vault.enc");

        {
            let store = EncryptedVaultSecretStore::open(&path, "master-secret-99").unwrap();
            store.set("cred-1", b"super-secret-password").unwrap();
            let fetched = store.get("cred-1").unwrap().unwrap();
            assert_eq!(fetched.as_slice(), b"super-secret-password");
        }

        // Raw file must never contain plaintext secret
        let raw_file = std::fs::read_to_string(&path).unwrap();
        assert!(!raw_file.contains("super-secret-password"));

        // Reopen with wrong master key fails
        let bad = EncryptedVaultSecretStore::open(&path, "wrong-master");
        assert!(bad.is_err());

        // Reopen with right master key restores secret and deletes cleanly
        let reopened = EncryptedVaultSecretStore::open(&path, "master-secret-99").unwrap();
        assert_eq!(
            reopened.get("cred-1").unwrap().unwrap().as_slice(),
            b"super-secret-password"
        );
        reopened.delete("cred-1").unwrap();
        assert!(reopened.get("cred-1").unwrap().is_none());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn managed_vault_enforces_lock_unlock_passphrase_change_and_legacy_migration() {
        let dir =
            std::env::temp_dir().join(format!("termpulse-managed-vault-{}", uuid::Uuid::new_v4()));
        let path = dir.join("vault.enc");

        // Fresh vault starts locked and never writes secrets until passphrase is configured
        let vault = ManagedVaultSecretStore::open(&path, Some("legacy-path-key".into()));
        assert!(!vault.vault_exists());
        assert!(!vault.is_unlocked());
        assert!(matches!(vault.set("k1", b"secret"), Err(CoreError::VaultLocked)));

        // Rejects too-short passphrase (< 10 characters)
        assert!(vault.setup_passphrase("123").is_err());
        assert!(vault.setup_passphrase("123456789").is_err());

        // Setup creates encrypted vault and unlocks it
        vault.setup_passphrase("strong-pass-1").unwrap();
        assert!(vault.vault_exists());
        assert!(vault.is_unlocked());
        vault.set("cred:1", b"my-ssh-password").unwrap();

        // Locking wipes memory and blocks access
        vault.lock();
        assert!(!vault.is_unlocked());
        assert!(matches!(vault.get("cred:1"), Err(CoreError::VaultLocked)));

        // Reopening existing user-protected vault starts locked
        let reopened = ManagedVaultSecretStore::open(&path, Some("legacy-path-key".into()));
        assert!(reopened.vault_exists());
        assert!(!reopened.is_unlocked());
        assert!(!reopened.is_legacy_detected());
        assert!(reopened.unlock("wrong-pass").is_err());
        reopened.unlock("strong-pass-1").unwrap();
        assert_eq!(
            reopened.get("cred:1").unwrap().unwrap().as_slice(),
            b"my-ssh-password"
        );

        // Passphrase rotation re-encrypts with new key
        reopened
            .change_passphrase(Some("strong-pass-1"), "new-strong-pass-2")
            .unwrap();
        reopened.lock();
        assert!(reopened.unlock("strong-pass-1").is_err());
        reopened.unlock("new-strong-pass-2").unwrap();
        assert_eq!(
            reopened.get("cred:1").unwrap().unwrap().as_slice(),
            b"my-ssh-password"
        );

        // Legacy v1.0.0 vault detection & migration
        let legacy_path = dir.join("legacy-vault.enc");
        {
            let old = EncryptedVaultSecretStore::open(&legacy_path, "legacy-key-xyz").unwrap();
            old.set("cred:old", b"old-secret").unwrap();
        }
        let migrated =
            ManagedVaultSecretStore::open(&legacy_path, Some("legacy-key-xyz".into()));
        assert!(migrated.is_legacy_detected());
        assert!(migrated.is_unlocked());
        migrated
            .change_passphrase(None, "upgraded-master-pass")
            .unwrap();
        assert!(!migrated.is_legacy_detected());
        migrated.lock();
        assert!(migrated.unlock("legacy-key-xyz").is_err());
        migrated.unlock("upgraded-master-pass").unwrap();
        assert_eq!(
            migrated.get("cred:old").unwrap().unwrap().as_slice(),
            b"old-secret"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hybrid_store_supports_injected_mobile_native_backend_and_fallback() {
        struct MockNativeStore {
            data: RwLock<HashMap<String, Zeroizing<Vec<u8>>>>,
        }
        impl SecretStore for MockNativeStore {
            fn set(&self, secret_ref: &str, secret: &[u8]) -> Result<(), CoreError> {
                self.data
                    .write()
                    .unwrap()
                    .insert(secret_ref.to_string(), Zeroizing::new(secret.to_vec()));
                Ok(())
            }
            fn get(&self, secret_ref: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CoreError> {
                Ok(self.data.read().unwrap().get(secret_ref).cloned())
            }
            fn delete(&self, secret_ref: &str) -> Result<(), CoreError> {
                self.data.write().unwrap().remove(secret_ref);
                Ok(())
            }
            fn backend_name(&self) -> &'static str {
                "android-keystore"
            }
        }

        let dir = std::env::temp_dir().join(format!(
            "termpulse-hybrid-native-{}",
            uuid::Uuid::new_v4()
        ));
        let vault_path = dir.join("vault.enc");
        let native = Arc::new(MockNativeStore {
            data: RwLock::new(HashMap::new()),
        });
        let store =
            HybridSecretStore::open_with_primary(native, true, &vault_path, "legacy").unwrap();
        assert_eq!(store.backend_name(), "android-keystore");
        assert_eq!(store.status().backend, "android-keystore");
        assert!(!store.status().using_fallback);

        store.set("cred:mobile", b"token-123").unwrap();
        assert_eq!(
            store.get("cred:mobile").unwrap().unwrap().as_slice(),
            b"token-123"
        );
        store.delete("cred:mobile").unwrap();
        assert!(store.get("cred:mobile").unwrap().is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn managed_vault_auto_locks_after_idle_timeout_and_allows_disable() {
        let dir = std::env::temp_dir().join(format!(
            "termpulse-vault-idle-{}",
            uuid::Uuid::new_v4()
        ));
        let path = dir.join("vault.enc");

        let vault = ManagedVaultSecretStore::open(&path, None);
        assert_eq!(vault.idle_timeout_minutes(), DEFAULT_VAULT_IDLE_TIMEOUT_MINUTES);

        vault.setup_passphrase("idle-lock-pass-1").unwrap();
        vault.set("cred:k", b"secret-val").unwrap();
        vault.set_idle_timeout(Duration::from_millis(40));
        assert!(vault.is_unlocked());

        // Wait past idle timeout -> automatically locks and wipes memory
        std::thread::sleep(Duration::from_millis(65));
        assert!(!vault.is_unlocked());
        assert!(matches!(vault.get("cred:k"), Err(CoreError::VaultLocked)));

        // Re-unlock with timeout disabled (0) -> remains unlocked past previous window
        vault.set_idle_timeout(Duration::ZERO);
        vault.unlock("idle-lock-pass-1").unwrap();
        std::thread::sleep(Duration::from_millis(65));
        assert!(vault.is_unlocked());
        assert_eq!(
            vault.get("cred:k").unwrap().unwrap().as_slice(),
            b"secret-val"
        );

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn hybrid_store_handles_single_entry_size_fallback_without_disabling_keyring_or_shadowing() {
        struct SizeLimitedKeyring {
            max_bytes: usize,
            data: RwLock<HashMap<String, Zeroizing<Vec<u8>>>>,
        }
        impl SecretStore for SizeLimitedKeyring {
            fn set(&self, secret_ref: &str, secret: &[u8]) -> Result<(), CoreError> {
                if secret.len() > self.max_bytes {
                    return Err(CoreError::SecretStore("credential blob too large".into()));
                }
                self.data
                    .write()
                    .unwrap()
                    .insert(secret_ref.to_string(), Zeroizing::new(secret.to_vec()));
                Ok(())
            }
            fn get(&self, secret_ref: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CoreError> {
                Ok(self.data.read().unwrap().get(secret_ref).cloned())
            }
            fn delete(&self, secret_ref: &str) -> Result<(), CoreError> {
                self.data.write().unwrap().remove(secret_ref);
                Ok(())
            }
            fn backend_name(&self) -> &'static str {
                "os-keyring"
            }
            fn is_available(&self) -> bool {
                true
            }
        }

        let dir = std::env::temp_dir().join(format!(
            "termpulse-hybrid-split-{}",
            uuid::Uuid::new_v4()
        ));
        let vault_path = dir.join("vault.enc");
        let primary = Arc::new(SizeLimitedKeyring {
            max_bytes: 32,
            data: RwLock::new(HashMap::new()),
        });
        let store =
            HybridSecretStore::open_with_primary(primary, true, &vault_path, "legacy").unwrap();

        // Short secret stored in primary keyring
        store.set("cred:1", b"short-pass").unwrap();
        assert_eq!(store.status().backend, "os-keyring");

        // Setup fallback vault, then overwrite cred:1 with an oversized key (> 32 bytes)
        store.setup_fallback_passphrase("hybrid-master-pass-1").unwrap();
        let big_key = vec![b'K'; 64];
        store.set("cred:1", &big_key).unwrap();

        // Status accurately reports hybrid mode while keeping OS keyring available
        let st = store.status();
        assert_eq!(st.backend, "hybrid-keyring-vault");
        assert!(st.os_keyring_available);
        assert!(st.using_fallback);
        assert_eq!(st.vault_entry_count, Some(1));

        // Reading cred:1 returns the NEW big key (stale short-pass in primary was cleared!)
        assert_eq!(store.get("cred:1").unwrap().unwrap().as_slice(), big_key.as_slice());

        // Another short secret still goes into primary keyring
        store.set("cred:2", b"another-short").unwrap();
        assert_eq!(store.get("cred:2").unwrap().unwrap().as_slice(), b"another-short");
        assert_eq!(store.status().vault_entry_count, Some(1));

        let _ = std::fs::remove_dir_all(&dir);
    }
}
