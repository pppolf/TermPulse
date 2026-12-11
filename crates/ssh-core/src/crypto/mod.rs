use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

use crate::error::CoreError;

const SALT_LEN: usize = 16;
const NONCE_LEN: usize = 12;

const ENVELOPE_KDF_ARGON2ID: &str = "argon2id";
const ENVELOPE_CIPHER_AES_256_GCM: &str = "aes-256-gcm";

/// Explicit Argon2id v0x13 parameters for v2 envelopes (32 MiB, 3 iterations, 1 lane).
/// Exceeds OWASP minimum recommendations while remaining responsive on desktop and mobile.
pub const DEFAULT_V2_MEMORY_KIB: u32 = 32 * 1024;
pub const DEFAULT_V2_ITERATIONS: u32 = 3;
pub const DEFAULT_V2_PARALLELISM: u32 = 1;

const MIN_V2_MEMORY_KIB: u32 = 8 * 1024;
const MAX_V2_MEMORY_KIB: u32 = 512 * 1024;
const MIN_V2_ITERATIONS: u32 = 1;
const MAX_V2_ITERATIONS: u32 = 20;
const MIN_V2_PARALLELISM: u32 = 1;
const MAX_V2_PARALLELISM: u32 = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct KdfParams {
    pub memory_kib: u32,
    pub iterations: u32,
    pub parallelism: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        Self {
            memory_kib: DEFAULT_V2_MEMORY_KIB,
            iterations: DEFAULT_V2_ITERATIONS,
            parallelism: DEFAULT_V2_PARALLELISM,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EncryptedEnvelope {
    pub version: u32,
    pub kdf: String,
    pub cipher: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kdf_params: Option<KdfParams>,
    pub salt_b64: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
}

fn validate_kdf_params(params: KdfParams) -> Result<Params, CoreError> {
    if !(MIN_V2_MEMORY_KIB..=MAX_V2_MEMORY_KIB).contains(&params.memory_kib) {
        return Err(CoreError::Crypto(format!(
            "unsupported Argon2 memory parameter: {} KiB",
            params.memory_kib
        )));
    }
    if !(MIN_V2_ITERATIONS..=MAX_V2_ITERATIONS).contains(&params.iterations) {
        return Err(CoreError::Crypto(format!(
            "unsupported Argon2 iteration parameter: {}",
            params.iterations
        )));
    }
    if !(MIN_V2_PARALLELISM..=MAX_V2_PARALLELISM).contains(&params.parallelism) {
        return Err(CoreError::Crypto(format!(
            "unsupported Argon2 parallelism parameter: {}",
            params.parallelism
        )));
    }
    Params::new(
        params.memory_kib,
        params.iterations,
        params.parallelism,
        Some(32),
    )
    .map_err(|e| CoreError::Crypto(format!("invalid Argon2 parameters: {e}")))
}

fn derive_key_v1(passphrase: &str, salt: &[u8]) -> Result<Zeroizing<[u8; 32]>, CoreError> {
    if passphrase.is_empty() {
        return Err(CoreError::Crypto("passphrase cannot be empty".into()));
    }
    let mut key = Zeroizing::new([0u8; 32]);
    Argon2::default()
        .hash_password_into(passphrase.as_bytes(), salt, &mut *key)
        .map_err(|e| CoreError::Crypto(format!("key derivation failed: {e}")))?;
    Ok(key)
}

fn derive_key_v2(
    passphrase: &str,
    salt: &[u8],
    kdf_params: KdfParams,
) -> Result<Zeroizing<[u8; 32]>, CoreError> {
    if passphrase.is_empty() {
        return Err(CoreError::Crypto("passphrase cannot be empty".into()));
    }
    let params = validate_kdf_params(kdf_params)?;
    let argon2 = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon2
        .hash_password_into(passphrase.as_bytes(), salt, &mut *key)
        .map_err(|e| CoreError::Crypto(format!("key derivation failed: {e}")))?;
    Ok(key)
}

fn build_v2_aad(
    version: u32,
    kdf: &str,
    cipher: &str,
    params: KdfParams,
    salt_b64: &str,
    nonce_b64: &str,
) -> Vec<u8> {
    format!(
        "termpulse-envelope-v2|{version}|{kdf}|{cipher}|m={}|t={}|p={}|{salt_b64}|{nonce_b64}",
        params.memory_kib, params.iterations, params.parallelism
    )
    .into_bytes()
}

/// Encrypts `plaintext` into a version 2 envelope using explicit Argon2id parameters
/// and AES-256-GCM with all envelope metadata authenticated as AAD.
pub fn encrypt_with_passphrase(
    plaintext: &[u8],
    passphrase: &str,
) -> Result<EncryptedEnvelope, CoreError> {
    let mut salt = [0u8; SALT_LEN];
    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom::fill(&mut salt).map_err(|e| CoreError::Crypto(format!("rng failed: {e}")))?;
    getrandom::fill(&mut nonce_bytes)
        .map_err(|e| CoreError::Crypto(format!("rng failed: {e}")))?;

    let kdf_params = KdfParams::default();
    let salt_b64 = BASE64.encode(salt);
    let nonce_b64 = BASE64.encode(nonce_bytes);
    let aad = build_v2_aad(
        2,
        ENVELOPE_KDF_ARGON2ID,
        ENVELOPE_CIPHER_AES_256_GCM,
        kdf_params,
        &salt_b64,
        &nonce_b64,
    );

    let key_bytes = derive_key_v2(passphrase, &salt, kdf_params)?;
    let key = Key::<Aes256Gcm>::from(*key_bytes);
    let cipher = Aes256Gcm::new(&key);
    let nonce = Nonce::from(nonce_bytes);

    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad: &aad,
            },
        )
        .map_err(|_| CoreError::Crypto("encryption failed".into()))?;

    Ok(EncryptedEnvelope {
        version: 2,
        kdf: ENVELOPE_KDF_ARGON2ID.to_string(),
        cipher: ENVELOPE_CIPHER_AES_256_GCM.to_string(),
        kdf_params: Some(kdf_params),
        salt_b64,
        nonce_b64,
        ciphertext_b64: BASE64.encode(ciphertext),
    })
}

/// Decrypts an `EncryptedEnvelope` (supports both v2 AAD-authenticated envelopes and
/// legacy v1 envelopes for backward compatibility with existing vaults and backup bundles).
pub fn decrypt_with_passphrase(
    envelope: &EncryptedEnvelope,
    passphrase: &str,
) -> Result<Zeroizing<Vec<u8>>, CoreError> {
    if envelope.kdf != ENVELOPE_KDF_ARGON2ID {
        return Err(CoreError::Crypto(format!(
            "unsupported envelope kdf: {}",
            envelope.kdf
        )));
    }
    if envelope.cipher != ENVELOPE_CIPHER_AES_256_GCM {
        return Err(CoreError::Crypto(format!(
            "unsupported envelope cipher: {}",
            envelope.cipher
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

    if salt.len() != SALT_LEN {
        return Err(CoreError::Crypto("invalid salt length".into()));
    }
    if nonce_vec.len() != NONCE_LEN {
        return Err(CoreError::Crypto("invalid nonce length".into()));
    }
    let mut nonce_arr = [0u8; NONCE_LEN];
    nonce_arr.copy_from_slice(&nonce_vec);
    let nonce = Nonce::from(nonce_arr);

    match envelope.version {
        1 => {
            let key_bytes = derive_key_v1(passphrase, &salt)?;
            let key = Key::<Aes256Gcm>::from(*key_bytes);
            let cipher = Aes256Gcm::new(&key);
            let plaintext = cipher
                .decrypt(&nonce, ciphertext.as_ref())
                .map_err(|_| {
                    CoreError::Crypto("decryption failed (wrong passphrase or corrupted data)".into())
                })?;
            Ok(Zeroizing::new(plaintext))
        }
        2 => {
            let kdf_params = envelope.kdf_params.ok_or_else(|| {
                CoreError::Crypto("missing kdfParams in v2 encrypted envelope".into())
            })?;
            let aad = build_v2_aad(
                envelope.version,
                &envelope.kdf,
                &envelope.cipher,
                kdf_params,
                &envelope.salt_b64,
                &envelope.nonce_b64,
            );
            let key_bytes = derive_key_v2(passphrase, &salt, kdf_params)?;
            let key = Key::<Aes256Gcm>::from(*key_bytes);
            let cipher = Aes256Gcm::new(&key);
            let plaintext = cipher
                .decrypt(
                    &nonce,
                    Payload {
                        msg: ciphertext.as_ref(),
                        aad: &aad,
                    },
                )
                .map_err(|_| {
                    CoreError::Crypto("decryption failed (wrong passphrase or corrupted data)".into())
                })?;
            Ok(Zeroizing::new(plaintext))
        }
        other => Err(CoreError::Crypto(format!(
            "unsupported encrypted envelope version: {other}"
        ))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_v2_and_wrong_passphrase_rejected() {
        let secret = b"ssh-work encrypted bundle payload";
        let env = encrypt_with_passphrase(secret, "strong-pass-123").expect("encrypt ok");
        assert_eq!(env.version, 2);
        assert_eq!(env.kdf_params, Some(KdfParams::default()));

        let dec = decrypt_with_passphrase(&env, "strong-pass-123").expect("decrypt ok");
        assert_eq!(dec.as_slice(), secret);

        let bad = decrypt_with_passphrase(&env, "wrong-pass");
        assert!(matches!(bad, Err(CoreError::Crypto(_))));
    }

    #[test]
    fn v2_rejects_tampered_metadata_via_aad_and_validates_kdf_bounds() {
        let secret = b"aad-bound payload";
        let env = encrypt_with_passphrase(secret, "strong-pass-123").expect("encrypt ok");

        let mut bad_kdf = env.clone();
        bad_kdf.kdf = "pbkdf2".into();
        assert!(decrypt_with_passphrase(&bad_kdf, "strong-pass-123").is_err());

        let mut bad_cipher = env.clone();
        bad_cipher.cipher = "aes-128-gcm".into();
        assert!(decrypt_with_passphrase(&bad_cipher, "strong-pass-123").is_err());

        let mut bad_params = env.clone();
        bad_params.kdf_params = Some(KdfParams {
            memory_kib: 16 * 1024,
            iterations: 2,
            parallelism: 1,
        });
        assert!(decrypt_with_passphrase(&bad_params, "strong-pass-123").is_err());

        let mut dos_params = env.clone();
        dos_params.kdf_params = Some(KdfParams {
            memory_kib: 2 * 1024 * 1024,
            iterations: 99,
            parallelism: 1,
        });
        assert!(decrypt_with_passphrase(&dos_params, "strong-pass-123").is_err());

        // Attempting to downgrade v2 envelope to v1 must also fail decryption
        let mut downgrade = env.clone();
        downgrade.version = 1;
        assert!(decrypt_with_passphrase(&downgrade, "strong-pass-123").is_err());
    }

    #[test]
    fn decrypts_legacy_v1_envelope_for_backward_compatibility() {
        let salt = [7u8; SALT_LEN];
        let nonce_bytes = [9u8; NONCE_LEN];
        let secret = b"legacy v1 vault payload";
        let key_bytes = derive_key_v1("legacy-pass-123", &salt).unwrap();
        let cipher = Aes256Gcm::new(&Key::<Aes256Gcm>::from(*key_bytes));
        let ciphertext = cipher
            .encrypt(&Nonce::from(nonce_bytes), secret.as_slice())
            .unwrap();

        let v1 = EncryptedEnvelope {
            version: 1,
            kdf: ENVELOPE_KDF_ARGON2ID.into(),
            cipher: ENVELOPE_CIPHER_AES_256_GCM.into(),
            kdf_params: None,
            salt_b64: BASE64.encode(salt),
            nonce_b64: BASE64.encode(nonce_bytes),
            ciphertext_b64: BASE64.encode(ciphertext),
        };

        let plain = decrypt_with_passphrase(&v1, "legacy-pass-123").expect("v1 decrypt ok");
        assert_eq!(plain.as_slice(), secret);
    }
}
