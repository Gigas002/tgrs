//! Authenticated encryption for MTProto auth keys and local session secrets.
//!
//! Delegates to [`grammers_crypto::aead`] (`ChaCha20-Poly1305` with a 256-bit
//! key derived from the caller's keychain secret via domain-separated SHA-256,
//! fresh 96-bit random nonces, and [`zeroize::Zeroizing`] key/plaintext buffers)
//! while preserving `tgrs-engine`'s on-disk `TGRSKEY1` / `TGRSRAW1` envelope
//! format for backward compatibility with existing `engine.db` files.

use grammers_crypto::aead::EnvelopeFormat;
use zeroize::Zeroizing;

/// Failures while sealing or opening an auth-key / secret blob.
pub use grammers_crypto::aead::AeadError as CryptoError;

/// On-disk envelope format for `tgrs-engine` encrypted auth keys and cached DB records.
const TGRS_ENGINE_V1: EnvelopeFormat = EnvelopeFormat {
    encrypted_magic: b"TGRSKEY1",
    plaintext_magic: b"TGRSRAW1",
    kdf_domain: b"tgrs-engine:auth-key:v1:",
};

/// Encrypts `plaintext` with `key_secret`, binding `aad` (e.g. `dc_id` or table/row key)
/// as associated authenticated data.
///
/// If `key_secret` is empty, stores a tagged plaintext blob (`TGRSRAW1`).
pub fn seal(key_secret: &str, aad: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, CryptoError> {
    TGRS_ENGINE_V1.seal(key_secret, aad, plaintext)
}

/// Decrypts a blob produced by [`seal`], verifying `aad` and returning
/// zeroizing plaintext bytes.
pub fn open(key_secret: &str, aad: &[u8], blob: &[u8]) -> Result<Zeroizing<Vec<u8>>, CryptoError> {
    TGRS_ENGINE_V1.open(key_secret, aad, blob)
}

/// Re-seals `blob` from `old_key` to `new_key` under the same `aad`.
pub fn rotate(
    old_key: &str,
    new_key: &str,
    aad: &[u8],
    blob: &[u8],
) -> Result<Vec<u8>, CryptoError> {
    TGRS_ENGINE_V1.rotate(old_key, new_key, aad, blob)
}

/// Returns `true` when `blob` carries the encrypted header tag.
pub fn is_encrypted_blob(blob: &[u8]) -> bool {
    TGRS_ENGINE_V1.is_encrypted(blob)
}

#[cfg(test)]
mod tests;
