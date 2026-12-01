use aes_gcm::aead::{Aead, KeyInit};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use argon2::Argon2;
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::CoreError;

const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedEnvelope {
    pub version: u32,
    pub kdf: String,
    pub cipher: String,
    pub salt_b64: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

fn derive_key(passphrase: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, CoreError> {
    if passphrase.is_empty() {
        return Err(CoreError::Crypto("passphrase cannot be empty".into()));
    }
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut *key)
        .map_err(|e| CoreError::Crypto(format!("key derivation failed: {e}")))?;
    Ok(key)
}

/// Encrypts `plaintext` using Argon2id key derivation + AES-256-GCM.
pub fn encrypt_with_passphrase(
    plaintext: &[u8],
    passphrase: &str,
) -> Result<EncryptedEnvelope, CoreError> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom::fill(&mut salt).map_err(|e| CoreError::Crypto(format!("rng failed: {e}")))?;
    getrandom::fill(&mut nonce_bytes)
        .map_err(|e| CoreError::Crypto(format!("rng failed: {e}")))?;

    let key_bytes = derive_key(passphrase, &salt)?;
    let key = Key::<Aes256Gcm>::from(*key_bytes);
    let cipher = Aes256Gcm::new(&key);
    let nonce = Nonce::from(nonce_bytes);

    let ciphertext = cipher
        .encrypt(&nonce, plaintext)
        .map_err(|_| CoreError::Crypto("encryption failed".into()))?;

    Ok(EncryptedEnvelope {
        version: 1,
        kdf: "argon2id".to_string(),
        cipher: "aes-256-gcm".to_string(),
        salt_b64: BASE64.encode(salt),
        nonce_b64: BASE64.encode(nonce_bytes),
        ciphertext_b64: BASE64.encode(ciphertext),
    })
}

/// Decrypts an `EncryptedEnvelope` produced by `encrypt_with_passphrase`.
pub fn decrypt_with_passphrase(
    envelope: &EncryptedEnvelope,
    passphrase: &str,
) -> Result<Zeroizing<Vec<u8>>, CoreError> {
    if envelope.version != 1 {
        return Err(CoreError::Crypto(format!(
            "unsupported encrypted envelope version: {}",
            envelope.version
        )));
    }
    let salt = BASE64
        .decode(&envelope.salt_b64)
        .map_err(|_| CoreError::Crypto("invalid base64 salt".into()))?;
    let nonce_vec = BASE64
        .decode(&envelope.nonce_b64)
        .map_err(|_| CoreError::Crypto("invalid base64 nonce".into()))?;
    let ciphertext = BASE64
        .decode(&envelope.ciphertext_b64)
        .map_err(|_| CoreError::Crypto("invalid base64 ciphertext".into()))?;

    if nonce_vec.len() != NONCE_LEN {
        return Err(CoreError::Crypto("invalid nonce length".into()));
    }
    let mut nonce_arr = [0u8; NONCE_LEN];
    nonce_arr.copy_from_slice(&nonce_vec);

    let key_bytes = derive_key(passphrase, &salt)?;
    let key = Key::<Aes256Gcm>::from(*key_bytes);
    let cipher = Aes256Gcm::new(&key);
    let nonce = Nonce::from(nonce_arr);

    let plaintext = cipher
        .decrypt(&nonce, ciphertext.as_ref())
        .map_err(|_| CoreError::Crypto("decryption failed (wrong passphrase or corrupted data)".into()))?;

    Ok(Zeroizing::new(plaintext))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_wrong_passphrase_rejected() {
        let secret = b"ssh-work encrypted bundle payload";
        let env = encrypt_with_passphrase(secret, "strong-pass-123").expect("encrypt ok");
        assert_eq!(env.version, 1);

        let dec = decrypt_with_passphrase(&env, "strong-pass-123").expect("decrypt ok");
        assert_eq!(dec.as_slice(), secret);

        let bad = decrypt_with_passphrase(&env, "wrong-pass");
        assert!(matches!(bad, Err(CoreError::Crypto(_))));
    }
}
