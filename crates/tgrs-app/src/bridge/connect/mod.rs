//! Starting TDLib and signing in, the same for every frontend.

use std::{path::PathBuf, sync::Arc};

use tgrs_client::{
    Authenticator, Client, ClientError, ClientParams as TdParams, Notification, TdLogging,
    store::Store,
};
use tgrs_core::model::TdChatList;
use tokio::sync::mpsc::UnboundedReceiver;

use super::{
    backend::BackendConfig,
    database::{self, DatabaseKeyError},
};
use crate::{config::CredentialStore, credentials::Keychain};

/// Chats fetched at startup so the list reaches its latest state quickly.
const INITIAL_CHATS: i32 = 200;

/// Why there's no signed-in client.
#[derive(Debug, thiserror::Error)]
pub enum ConnectError {
    /// The database's key can't be used.
    #[error(transparent)]
    DatabaseKey(#[from] DatabaseKeyError),

    /// The configured Telegram backend could not be opened.
    #[error(transparent)]
    Backend(#[from] ClientError),

    /// Signing in didn't finish.
    #[error("not authorized")]
    NotAuthorized,
}

/// A started TDLib client.
pub struct Connection {
    /// The client.
    pub client: Client,
    /// The store's changes, for [`super::Backend::notify`].
    pub notifications: UnboundedReceiver<Notification>,
    keychain: Option<Keychain>,
    credentials: CredentialStore,
    database_dir: PathBuf,
}

impl Connection {
    /// Starts TDLib over `store`, opening its database with the key from the keychain.
    pub async fn open(
        mut params: TdParams,
        tdlib_log: &TdLogging,
        credentials: CredentialStore,
        store: Arc<Store>,
    ) -> Result<Self, ConnectError> {
        let database_dir = params.database_dir.clone();
        let mut keychain = database::open(credentials)?;
        params.database_encryption_key =
            database::load_key(&mut keychain, credentials, &database_dir)?;
        if let Err(e) = tgrs_client::configure_logging(params.backend, tdlib_log) {
            tracing::error!("failed to set up the backend log: {}", e.message);
        }
        let mut client = Client::open(store, params)?;
        let (notify, notifications) = tokio::sync::mpsc::unbounded_channel();
        client.start(notify);
        client.set_logging(tdlib_log).await;
        Ok(Self {
            client,
            notifications,
            keychain,
            credentials,
            database_dir,
        })
    }

    /// Signs in, asking `auth`, then loads the chat list and sets the client up as
    /// `config` says.
    pub async fn sign_in(
        &mut self,
        auth: &mut impl Authenticator,
        config: &BackendConfig,
    ) -> Result<(), ConnectError> {
        self.client.authorize(auth).await;
        if !self.client.is_authorized() {
            return Err(ConnectError::NotAuthorized);
        }
        if let Some(keychain) = &self.keychain
            && !self.client.is_database_encrypted()
        {
            database::encrypt(
                &mut self.client,
                keychain,
                self.credentials,
                &self.database_dir,
            )
            .await?;
        }
        let client = &mut self.client;
        client.use_quick_ack().await;
        client.get_me().await;
        // None of the frontends plays them: they arrive as text instead
        client.disable_animated_emoji(true).await;
        client.load_chats(TdChatList::Main, INITIAL_CHATS).await;
        // For the archive row's preview and unread count
        client.load_chats(TdChatList::Archive, INITIAL_CHATS).await;
        if config.notifications.enabled {
            client.enable_notifications().await;
        }
        // Telegram API terms §1.4 forbid hiding online status in the client.
        client.online().await;
        Ok(())
    }

    /// Signs out for good: TDLib destroys the database, and its key is forgotten. Signs in
    /// first, asking `auth`, unless the database holds a session.
    pub async fn log_out(mut self, auth: &mut impl Authenticator) -> Result<(), ConnectError> {
        self.client.authorize(auth).await;
        let signed_in = self.client.is_authorized();
        if signed_in {
            self.client.log_out().await;
            // TDLib destroys the database when logging out
            database::forget_key(self.credentials, &self.database_dir);
            self.client.authorize(auth).await;
        }
        self.client.join().await;
        if signed_in {
            Ok(())
        } else {
            Err(ConnectError::NotAuthorized)
        }
    }

    /// Signs out an active session in place: destroys the backend session and forgets its key.
    pub async fn log_out_session(&mut self) {
        self.client.log_out().await;
        database::forget_key(self.credentials, &self.database_dir);
    }

    /// Closes the client; its database is kept.
    pub async fn close(mut self, auth: &mut impl Authenticator) {
        if self.client.is_authorized() {
            self.client.offline().await;
            self.client.close().await;
            // Takes the authorization updates in until TDLib reports `Closed`
            self.client.authorize(auth).await;
        }
        self.client.join().await;
    }
}
