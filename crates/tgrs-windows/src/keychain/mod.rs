//! Secrets in Credential Manager.

use std::sync::Arc;

/// The store of the user who runs tgrs.
pub fn store() -> keyring_core::Result<Arc<keyring_core::CredentialStore>> {
    Ok(windows_native_keyring_store::Store::new()?)
}
