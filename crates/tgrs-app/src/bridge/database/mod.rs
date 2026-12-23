//! Keeping the TDLib database encrypted with a key from the system keychain, as
//! `[credentials] store` asks.

use std::path::Path;

use tgrs_tdlib::client::Client;

use crate::{
    config::CredentialStore,
    credentials::{CredentialsError, Keychain},
};

/// Why the database's key can't be used.
#[derive(Debug, thiserror::Error)]
pub enum DatabaseKeyError {
    /// The settings ask for the keychain, and it failed.
    #[error(
        "{0} (set `[credentials] store` in config.toml to \"auto\" or \"plain\" to run without the keychain)"
    )]
    Keychain(#[from] CredentialsError),

    /// TDLib refused the new key.
    #[error("failed to encrypt the TDLib database: {0}")]
    Encrypt(String),
}

/// The keychain to use; `None` leaves the database unencrypted.
pub fn open(store: CredentialStore) -> Result<Option<Keychain>, DatabaseKeyError> {
    match store {
        CredentialStore::Plain => Ok(None),
        CredentialStore::Keychain => Ok(Some(blocking(Keychain::system)?)),
        CredentialStore::Auto => match blocking(Keychain::system) {
            Ok(keychain) => Ok(Some(keychain)),
            Err(e) => {
                tracing::warn!("keychain unavailable, the TDLib database stays unencrypted: {e}");
                Ok(None)
            }
        },
    }
}

/// The key to open the database with; empty when there is none.
pub fn load_key(
    keychain: &mut Option<Keychain>,
    store: CredentialStore,
    database_dir: &Path,
) -> Result<String, DatabaseKeyError> {
    let Some(chain) = keychain.as_ref() else {
        return Ok(String::new());
    };
    match blocking(|| chain.load_database_key(database_dir)) {
        Ok(key) => Ok(key.unwrap_or_default()),
        Err(e) if store == CredentialStore::Keychain => Err(e.into()),
        Err(e) => {
            tracing::warn!("failed to read the database key from the keychain: {e}");
            // Don't try to store a new key in a keychain that can't be read
            *keychain = None;
            Ok(String::new())
        }
    }
}

/// Encrypts the unencrypted database of an authorized client with a new key, saved in the
/// keychain first so a crash can't lose it.
pub async fn encrypt(
    client: &mut Client,
    keychain: &Keychain,
    store: CredentialStore,
    database_dir: &Path,
) -> Result<(), DatabaseKeyError> {
    match try_encrypt(client, keychain, database_dir).await {
        Ok(()) => {
            tracing::info!("encrypted the TDLib database with a key from the keychain");
            Ok(())
        }
        Err(e) if store == CredentialStore::Keychain => Err(e),
        Err(e) => {
            tracing::warn!("the TDLib database stays unencrypted: {e}");
            Ok(())
        }
    }
}

async fn try_encrypt(
    client: &mut Client,
    keychain: &Keychain,
    database_dir: &Path,
) -> Result<(), DatabaseKeyError> {
    let key = new_key()?;
    blocking(|| keychain.save_database_key(database_dir, &key))?;
    if let Err(e) = client.set_database_encryption_key(key).await {
        // The database is still unencrypted; on the next start the stale key fails to open
        // it and the database is opened without it.
        if let Err(e) = blocking(|| keychain.delete_database_key(database_dir)) {
            tracing::warn!("failed to remove the unused database key: {e}");
        }
        return Err(DatabaseKeyError::Encrypt(e.message));
    }
    Ok(())
}

#[cfg(feature = "keychain")]
fn new_key() -> Result<String, CredentialsError> {
    crate::credentials::generate_database_key()
}

#[cfg(not(feature = "keychain"))]
fn new_key() -> Result<String, CredentialsError> {
    Err(CredentialsError::Unsupported)
}

/// Forgets the key of a database that no longer exists (TDLib destroys it when logging
/// out). Failures are only logged.
pub fn forget_key(store: CredentialStore, database_dir: &Path) {
    if store == CredentialStore::Plain {
        return;
    }
    let result = blocking(Keychain::system)
        .and_then(|keychain| blocking(|| keychain.delete_database_key(database_dir)));
    if let Err(e) = result {
        tracing::warn!("failed to remove the database key from the keychain: {e}");
    }
}

/// Keychain calls block on D-Bus; keep them off the async workers.
fn blocking<T>(f: impl FnOnce() -> T) -> T {
    match tokio::runtime::Handle::try_current() {
        Ok(_) => tokio::task::block_in_place(f),
        Err(_) => f(),
    }
}
