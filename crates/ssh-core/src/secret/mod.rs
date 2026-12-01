use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::RwLock;

use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use zeroize::Zeroizing;

use crate::crypto::{decrypt_with_passphrase, encrypt_with_passphrase, EncryptedEnvelope};
use crate::error::CoreError;

const KEYRING_SERVICE: &str = "com.pppolf.termpulse";

/// Abstract secure credential store. Raw passwords, private keys, and passphrases
/// live here (referenced only by `secret_ref` from SQLite).
pub trait SecretStore: Send + Sync {
    fn set(&self, secret_ref: &str, secret: &[u8]) -> Result<(), CoreError>;
    fn get(&self, secret_ref: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CoreError>;
    fn delete(&self, secret_ref: &str) -> Result<(), CoreError>;
    fn backend_name(&self) -> &'static str;
}

/// OS-native secure storage via `keyring` (Windows Credential Manager, macOS Keychain,
/// Linux Secret Service).
pub struct KeyringSecretStore {
    service: String,
}

impl Default for KeyringSecretStore {
    fn default() -> Self {
        Self {
            service: KEYRING_SERVICE.to_string(),
        }
    }
}

impl SecretStore for KeyringSecretStore {
    fn set(&self, secret_ref: &str, secret: &[u8]) -> Result<(), CoreError> {
        let entry = keyring::Entry::new(&self.service, secret_ref)
            .map_err(|e| CoreError::SecretStore(e.to_string()))?;
        let encoded = Zeroizing::new(BASE64.encode(secret));
        entry
            .set_password(encoded.as_str())
            .map_err(|e| CoreError::SecretStore(e.to_string()))
    }

    fn get(&self, secret_ref: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CoreError> {
        let entry = keyring::Entry::new(&self.service, secret_ref)
            .map_err(|e| CoreError::SecretStore(e.to_string()))?;
        match entry.get_password() {
            Ok(encoded) => {
                let encoded = Zeroizing::new(encoded);
                let decoded = BASE64
                    .decode(encoded.as_str())
                    .map_err(|_| CoreError::SecretStore("stored secret encoding corrupted".into()))?;
                Ok(Some(Zeroizing::new(decoded)))
            }
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(err) => Err(CoreError::SecretStore(err.to_string())),
        }
    }

    fn delete(&self, secret_ref: &str) -> Result<(), CoreError> {
        let entry = keyring::Entry::new(&self.service, secret_ref)
            .map_err(|e| CoreError::SecretStore(e.to_string()))?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(err) => Err(CoreError::SecretStore(err.to_string())),
        }
    }

    fn backend_name(&self) -> &'static str {
        "os-keyring"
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

/// Selects OS keyring when available and healthy, falling back transparently to a local
/// encrypted vault file when OS keyring cannot be reached.
pub struct HybridSecretStore {
    primary: KeyringSecretStore,
    fallback: EncryptedVaultSecretStore,
}

impl HybridSecretStore {
    pub fn open(fallback_vault_path: impl AsRef<Path>, fallback_key: impl Into<String>) -> Result<Self, CoreError> {
        Ok(Self {
            primary: KeyringSecretStore::default(),
            fallback: EncryptedVaultSecretStore::open(fallback_vault_path, fallback_key)?,
        })
    }
}

impl SecretStore for HybridSecretStore {
    fn set(&self, secret_ref: &str, secret: &[u8]) -> Result<(), CoreError> {
        if self.primary.set(secret_ref, secret).is_ok() {
            return Ok(());
        }
        self.fallback.set(secret_ref, secret)
    }

    fn get(&self, secret_ref: &str) -> Result<Option<Zeroizing<Vec<u8>>>, CoreError> {
        if let Ok(Some(val)) = self.primary.get(secret_ref) {
            return Ok(Some(val));
        }
        self.fallback.get(secret_ref)
    }

    fn delete(&self, secret_ref: &str) -> Result<(), CoreError> {
        let _ = self.primary.delete(secret_ref);
        self.fallback.delete(secret_ref)
    }

    fn backend_name(&self) -> &'static str {
        "hybrid-keyring-vault"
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
}
