//! Authenticated encryption for MTProto auth keys and local session secrets.
//!
//! Uses `ChaCha20-Poly1305` with a 256-bit key derived from the caller's
//! keychain secret via domain-separated SHA-256 and a fresh 96-bit random nonce
//! per encryption (`getrandom`). Sensitive key material is wrapped in
//! [`zeroize::Zeroizing`] so it is wiped on drop.
//!
//! When the configured encryption key is empty (headless / no-keychain mode),
//! blobs are explicitly tagged as unencrypted (`TGRSRAW1`) so encrypted and
//! plaintext records can never be confused and key rotation can upgrade them.

use chacha20poly1305::aead::{Aead, KeyInit, Payload};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use sha2::{Digest, Sha256};
use thiserror::Error;
use zeroize::Zeroizing;

/// Magic header for `ChaCha20-Poly1305` encrypted blobs.
const ENCRYPTED_MAGIC: &[u8; 8] = b"TGRSKEY1";
/// Magic header for explicitly unencrypted blobs (empty keychain key).
const PLAINTEXT_MAGIC: &[u8; 8] = b"TGRSRAW1";
/// Domain separation prefix for key derivation.
const KDF_DOMAIN: &[u8] = b"tgrs-engine:auth-key:v1:";
/// Nonce length in bytes for `ChaCha20-Poly1305`.
const NONCE_LEN: usize = 12;

/// Failures while sealing or opening an auth-key / secret blob.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum CryptoError {
    /// Operating system RNG failed while generating a nonce.
    #[error("random nonce generation failed: {0}")]
    Rng(String),
    /// Blob header is truncated or has an unknown format tag.
    #[error("invalid encrypted blob format")]
    InvalidFormat,
    /// An encrypted blob was opened without providing an encryption key.
    #[error("session blob is encrypted but no encryption key was provided")]
    MissingKey,
    /// AEAD encryption or authentication/decryption failed (wrong key or tampered data).
    #[error("authentication or decryption failed")]
    AeadFailed,
}

/// Derives a 32-byte symmetric key from `passphrase` and `context`.
fn derive_key(passphrase: &str, context: &[u8]) -> Zeroizing<[u8; 32]> {
    let mut hasher = Sha256::new();
    hasher.update(KDF_DOMAIN);
    hasher.update((context.len() as u64).to_le_bytes());
    hasher.update(context);
    hasher.update(passphrase.as_bytes());
    let digest = hasher.finalize();
    let mut key = Zeroizing::new([0u8; 32]);
    key.copy_from_slice(&digest);
    key
}

/// Encrypts `plaintext` with `key_secret`, binding `aad` (e.g. `dc_id`) as
/// associated authenticated data.
///
/// If `key_secret` is empty, stores a tagged plaintext blob (`TGRSRAW1`).
pub fn seal(key_secret: &str, aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    if key_secret.is_empty() {
        let mut out = Vec::with_capacity(PLAINTEXT_MAGIC.len() + plaintext.len());
        out.extend_from_slice(PLAINTEXT_MAGIC);
        out.extend_from_slice(plaintext);
        return Ok(out);
    }

    let key_bytes = derive_key(key_secret, aad);
    let cipher = ChaCha20Poly1305::new(&Key::from(*key_bytes));

    let mut nonce_bytes = [0u8; NONCE_LEN];
    getrandom::fill(&mut nonce_bytes).map_err(|e| CryptoError::Rng(e.to_string()))?;
    let nonce = Nonce::from(nonce_bytes);

    let ciphertext = cipher
        .encrypt(
            &nonce,
            Payload {
                msg: plaintext,
                aad,
            },
        )
        .map_err(|_| CryptoError::AeadFailed)?;

    let mut out = Vec::with_capacity(ENCRYPTED_MAGIC.len() + NONCE_LEN + ciphertext.len());
    out.extend_from_slice(ENCRYPTED_MAGIC);
    out.extend_from_slice(&nonce_bytes);
    out.extend_from_slice(&ciphertext);
    Ok(out)
}

/// Decrypts a blob produced by [`seal`], verifying `aad` and returning
/// zeroizing plaintext bytes.
pub fn open(key_secret: &str, aad: &[u8], blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    if blob.len() < ENCRYPTED_MAGIC.len() {
        return Err(CryptoError::InvalidFormat);
    }
    let (magic, rest) = blob.split_at(ENCRYPTED_MAGIC.len());
    if magic == PLAINTEXT_MAGIC {
        return Ok(Zeroizing::new(rest.to_vec()));
    }
    if magic != ENCRYPTED_MAGIC {
        return Err(CryptoError::InvalidFormat);
    }
    if key_secret.is_empty() {
        return Err(CryptoError::MissingKey);
    }
    if rest.len() < NONCE_LEN {
        return Err(CryptoError::InvalidFormat);
    }
    let (nonce_bytes, ciphertext) = rest.split_at(NONCE_LEN);
    let nonce_arr: [u8; NONCE_LEN] = nonce_bytes
        .try_into()
        .map_err(|_| CryptoError::InvalidFormat)?;
    let key_bytes = derive_key(key_secret, aad);
    let cipher = ChaCha20Poly1305::new(&Key::from(*key_bytes));
    let nonce = Nonce::from(nonce_arr);
    let plaintext = cipher
        .decrypt(
            &nonce,
            Payload {
                msg: ciphertext,
                aad,
            },
        )
        .map_err(|_| CryptoError::AeadFailed)?;
    Ok(Zeroizing::new(plaintext))
}

/// Re-seals `blob` from `old_key` to `new_key` under the same `aad`.
pub fn rotate(
    old_key: &str,
    new_key: &str,
    aad: &[u8],
    blob: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    let plaintext = open(old_key, aad, blob)?;
    seal(new_key, aad, &plaintext)
}

/// Returns `true` when `blob` carries the encrypted header tag.
pub fn is_encrypted_blob(blob: &[u8]) -> bool {
    blob.starts_with(ENCRYPTED_MAGIC)
}

#[cfg(test)]
mod tests;
