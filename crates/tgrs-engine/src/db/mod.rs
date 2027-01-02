//! Dedicated local database for `tgrs-engine`.
//!
//! Stores auth keys (encrypted via [`crate::keyring_crypto`]), update sync
//! watermarks (`pts`/`qts`/`date`/`seq`), chats, users, topics, message history,
//! history gaps, outgoing send queue (`Pending`/`Sending`/`Failed`), and cached
//! file metadata in `<database_dir>/engine.db`.
//!
//! Never reads or modifies TDLib's database files.

use std::ops::RangeInclusive;
use std::path::Path;

use serde::{Deserialize, Serialize};
use tgrs_core::model::{ChatRecord, ClientError, MessageEntry, TopicEntry, UserRecord};
use thiserror::Error;
use zeroize::Zeroizing;

use crate::keyring_crypto::{self, CryptoError};

#[cfg(any(feature = "sqlite", feature = "turso"))]
mod codec;
pub mod memory;
pub mod schema;
#[cfg(feature = "sqlite")]
pub mod sqlite;
#[cfg(feature = "turso")]
pub mod turso;

#[cfg(test)]
mod tests;

pub use memory::MemoryStorage;
pub use schema::{ENGINE_DB_FILENAME, SCHEMA_VERSION, SCHEMA_VERSION_KEY};
#[cfg(feature = "sqlite")]
pub use sqlite::SqliteStorage;
#[cfg(feature = "turso")]
pub use turso::TursoStorage;

/// Errors returned by [`EngineDb`].
#[derive(Debug, Error)]
pub enum DbError {
    /// Underlying SQLite / Turso failure.
    #[error("database backend error: {0}")]
    Backend(String),
    /// Filesystem I/O failure.
    #[error("database I/O error: {0}")]
    Io(String),
    /// Serialization or schema decoding error.
    #[error("database codec error: {0}")]
    Codec(String),
    /// Auth-key encryption/decryption error.
    #[error("database crypto error: {0}")]
    Crypto(#[from] CryptoError),
}

impl From<DbError> for ClientError {
    fn from(err: DbError) -> Self {
        ClientError::new(0, err.to_string())
    }
}

/// Which storage engine backs an [`EngineDb`] instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StorageBackendKind {
    /// Ephemeral in-memory backend (tests and non-persistent runs).
    Memory,
    /// Default persistent SQLite backend via `rusqlite` (system `libsqlite3`).
    Sqlite,
    /// Experimental pure-Rust SQLite-compatible backend via `turso`.
    Turso,
}

/// MTProto update synchronization state persisted across restarts.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateState {
    /// Common update sequence watermark (`pts`).
    pub pts: i32,
    /// Secret/secondary update watermark (`qts`).
    pub qts: i32,
    /// Server unix timestamp of the last synchronized state.
    pub date: i32,
    /// Combined update sequence number (`seq`).
    pub seq: i32,
}

/// An un-fetched range of message IDs `(min_id, max_id)` in a chat or topic.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct HistoryGap {
    /// Chat identifier.
    pub chat_id: i64,
    /// Forum topic identifier (`0` for non-forum chats / general).
    pub topic_id: i32,
    /// Lower bound message id of the gap.
    pub min_id: i64,
    /// Upper bound message id of the gap.
    pub max_id: i64,
}

/// Up to where Telegram's updates were applied, for the next run to continue from.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct StreamState {
    /// Sequence number of the account's messages.
    pub pts: i32,
    /// Sequence number of secret chats and bots.
    pub qts: i32,
    /// Server time of the last update.
    pub date: i32,
    /// Sequence number of the packets.
    pub seq: i32,
    /// Channels and supergroups, which count for themselves.
    pub channels: Vec<ChannelStreamState>,
}

/// A channel's or supergroup's part of [`StreamState`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelStreamState {
    /// The channel, without the prefix of chat ids.
    pub id: i64,
    /// Sequence number of its messages.
    pub pts: i32,
    /// What Telegram wants to see to answer about it.
    pub access_hash: Option<i64>,
}

const STREAM_STATE_KEY: &str = "stream_state";

/// Lifecycle state of an outgoing message in the persistent send queue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SendQueueState {
    /// Waiting to be dispatched or retried.
    Pending,
    /// Currently in flight on the transport.
    Sending,
    /// Delivery failed; awaits manual retry or deletion.
    Failed,
}

impl SendQueueState {
    /// Canonical string stored in the `send_queue.state` column.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Sending => "sending",
            Self::Failed => "failed",
        }
    }
}

/// Serializable reply-quote payload persisted inside [`QueuedSend`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedTextQuote {
    /// Quoted excerpt from the replied-to message.
    pub text: String,
    /// UTF-16 code-unit offset of `text` inside the replied-to message.
    pub position: i32,
}

impl From<tgrs_core::model::TextQuote> for QueuedTextQuote {
    fn from(q: tgrs_core::model::TextQuote) -> Self {
        Self {
            text: q.text,
            position: q.position,
        }
    }
}

impl From<QueuedTextQuote> for tgrs_core::model::TextQuote {
    fn from(q: QueuedTextQuote) -> Self {
        Self {
            text: q.text,
            position: q.position,
        }
    }
}

/// Serializable link-preview options persisted inside [`QueuedSend`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedLinkPreview {
    /// Suppress the link preview card entirely.
    pub is_disabled: bool,
    /// Render the link preview above the message text.
    pub show_above_text: bool,
    /// Prefer a compact small thumbnail instead of a large preview.
    pub prefer_small_media: bool,
}

impl From<tgrs_core::model::LinkPreviewOptions> for QueuedLinkPreview {
    fn from(p: tgrs_core::model::LinkPreviewOptions) -> Self {
        Self {
            is_disabled: p.is_disabled,
            show_above_text: p.show_above_text,
            prefer_small_media: p.prefer_small_media,
        }
    }
}

impl From<QueuedLinkPreview> for tgrs_core::model::LinkPreviewOptions {
    fn from(p: QueuedLinkPreview) -> Self {
        Self {
            is_disabled: p.is_disabled,
            show_above_text: p.show_above_text,
            prefer_small_media: p.prefer_small_media,
        }
    }
}

/// Persistent outgoing message awaiting server confirmation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct QueuedSend {
    /// Negative temporary local message id shown in the UI until confirmed.
    pub local_id: i64,
    /// Target chat id.
    pub chat_id: i64,
    /// Optional forum topic id.
    pub topic_id: Option<i32>,
    /// Optional message id being replied to.
    pub reply_to: Option<i64>,
    /// Optional partial quote attached to `reply_to`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reply_quote: Option<QueuedTextQuote>,
    /// WebPage link preview options for outgoing messages.
    #[serde(default)]
    pub link_preview: QueuedLinkPreview,
    /// Send silently without alerting recipients.
    pub silent: bool,
    /// Plain message text.
    pub text: String,
    /// Current queue state.
    pub state: SendQueueState,
    /// Failure description when `state == SendQueueState::Failed`.
    pub error: String,
    /// Creation unix timestamp (seconds).
    pub created_at: i64,
    /// Number of delivery attempts so far.
    pub attempts: u32,
}

/// Metadata for a downloaded or partially downloaded media file in the cache.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CachedFileRecord {
    /// Backend file id.
    pub file_id: i32,
    /// Owning chat id (`0` if global/sticker/avatar).
    pub chat_id: i64,
    /// Absolute path on disk inside `<database_dir>/files`.
    pub local_path: String,
    /// Expected total size in bytes (`0` if unknown).
    pub size: i64,
    /// Bytes written to disk so far.
    pub downloaded_size: i64,
    /// True once all chunks have been written and verified.
    pub completed: bool,
    /// Last access unix timestamp (seconds) for cache eviction.
    pub last_accessed: i64,
}

/// Ids of channels and supergroups are at most this; those of users and basic groups above it.
pub(crate) const MAX_CHANNEL_CHAT_ID: i64 = -1_000_000_000_000;

/// Unified async database facade over Memory, SQLite (`rusqlite`), and Turso.
#[derive(Debug, Clone)]
pub enum EngineDb {
    /// Ephemeral in-memory storage.
    Memory(MemoryStorage),
    /// Default persistent SQLite storage (`rusqlite`, system `libsqlite3`).
    #[cfg(feature = "sqlite")]
    Sqlite(SqliteStorage),
    /// Experimental pure-Rust SQLite-compatible storage (`turso`).
    #[cfg(feature = "turso")]
    Turso(TursoStorage),
}

impl EngineDb {
    /// Creates an ephemeral in-memory database.
    pub fn memory() -> Self {
        Self::Memory(MemoryStorage::default())
    }

    /// Opens or creates a SQLite database at `path`.
    #[cfg(feature = "sqlite")]
    pub fn open_sqlite(path: impl AsRef<Path>) -> Result<Self, DbError> {
        Ok(Self::Sqlite(SqliteStorage::open(path)?))
    }

    /// Opens an in-memory SQLite database.
    #[cfg(feature = "sqlite")]
    pub fn open_sqlite_in_memory() -> Result<Self, DbError> {
        Ok(Self::Sqlite(SqliteStorage::open_in_memory()?))
    }

    /// Opens or creates a Turso database at `path`.
    #[cfg(feature = "turso")]
    pub async fn open_turso(path: impl AsRef<Path>) -> Result<Self, DbError> {
        Ok(Self::Turso(TursoStorage::open(path).await?))
    }

    /// Opens an in-memory Turso database.
    #[cfg(feature = "turso")]
    pub async fn open_turso_in_memory() -> Result<Self, DbError> {
        Ok(Self::Turso(TursoStorage::open_in_memory().await?))
    }

    /// Opens the default persistent database inside `database_dir` (`engine.db`).
    ///
    /// Uses `sqlite` when compiled in, else `turso`, else falls back to `memory`.
    pub async fn open_in_dir(database_dir: &Path) -> Result<Self, DbError> {
        let db_path = database_dir.join(ENGINE_DB_FILENAME);
        #[cfg(feature = "sqlite")]
        {
            Self::open_sqlite(db_path)
        }
        #[cfg(all(not(feature = "sqlite"), feature = "turso"))]
        {
            Self::open_turso(db_path).await
        }
        #[cfg(all(not(feature = "sqlite"), not(feature = "turso")))]
        {
            let _ = db_path;
            Ok(Self::memory())
        }
    }

    /// Returns which storage engine backs this instance.
    pub const fn kind(&self) -> StorageBackendKind {
        match self {
            Self::Memory(_) => StorageBackendKind::Memory,
            #[cfg(feature = "sqlite")]
            Self::Sqlite(_) => StorageBackendKind::Sqlite,
            #[cfg(feature = "turso")]
            Self::Turso(_) => StorageBackendKind::Turso,
        }
    }

    /// Configures the symmetric encryption key used to AEAD-seal persisted chats, users,
    /// topics, messages, and send-queue payloads at rest.
    pub fn set_encryption_key(&self, key: &str) {
        match self {
            Self::Memory(_) => {
                let _ = key;
            }
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.set_encryption_key(key),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.set_encryption_key(key),
        }
    }

    /// Re-encrypts every persisted chat, user, topic, message, and send-queue payload from
    /// `old_key` to `new_key` and activates `new_key` on this handle.
    pub async fn rotate_record_encryption(
        &self,
        old_key: &str,
        new_key: &str,
    ) -> Result<usize, DbError> {
        match self {
            Self::Memory(_) => {
                let _ = (old_key, new_key);
                Ok(0)
            }
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.rotate_record_encryption(old_key, new_key),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.rotate_record_encryption(old_key, new_key).await,
        }
    }

    /// Reads a metadata value by `key`.
    pub async fn get_meta(&self, key: &str) -> Result<Option<String>, DbError> {
        match self {
            Self::Memory(m) => m.get_meta(key),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.get_meta(key),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.get_meta(key).await,
        }
    }

    /// Writes a metadata value by `key`.
    pub async fn set_meta(&self, key: &str, value: &str) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.set_meta(key, value),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.set_meta(key, value),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.set_meta(key, value).await,
        }
    }

    /// Loads where the last run stopped receiving updates; `None` before the first.
    pub async fn load_stream_state(&self) -> Result<Option<StreamState>, DbError> {
        match self.get_meta(STREAM_STATE_KEY).await? {
            Some(json) => serde_json::from_str(&json)
                .map(Some)
                .map_err(|e| DbError::Codec(e.to_string())),
            None => Ok(None),
        }
    }

    /// Saves where receiving updates stopped.
    pub async fn save_stream_state(&self, state: &StreamState) -> Result<(), DbError> {
        let json = serde_json::to_string(state).map_err(|e| DbError::Codec(e.to_string()))?;
        self.set_meta(STREAM_STATE_KEY, &json).await
    }

    /// Loads the persisted MTProto update state (`pts`/`qts`/`date`/`seq`).
    pub async fn load_update_state(&self) -> Result<UpdateState, DbError> {
        match self.get_meta("update_state").await? {
            Some(json) => serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string())),
            None => Ok(UpdateState::default()),
        }
    }

    /// Persists the MTProto update state (`pts`/`qts`/`date`/`seq`).
    pub async fn save_update_state(&self, state: UpdateState) -> Result<(), DbError> {
        let json = serde_json::to_string(&state).map_err(|e| DbError::Codec(e.to_string()))?;
        self.set_meta("update_state", &json).await
    }

    /// Loads the logged-in user id (`0` if unset).
    pub async fn load_me_id(&self) -> Result<i64, DbError> {
        match self.get_meta("me_id").await? {
            Some(s) => s.parse::<i64>().map_err(|e| DbError::Codec(e.to_string())),
            None => Ok(0),
        }
    }

    /// Persists the logged-in user id.
    pub async fn save_me_id(&self, me_id: i64) -> Result<(), DbError> {
        self.set_meta("me_id", &me_id.to_string()).await
    }

    /// Loads the persisted home datacenter id (`None` if unset).
    pub async fn load_home_dc_id(&self) -> Result<Option<i32>, DbError> {
        match self.get_meta("home_dc_id").await? {
            Some(s) => s
                .parse::<i32>()
                .map(Some)
                .map_err(|e| DbError::Codec(e.to_string())),
            None => Ok(None),
        }
    }

    /// Persists the authorized account's home datacenter id.
    pub async fn save_home_dc_id(&self, dc_id: i32) -> Result<(), DbError> {
        self.set_meta("home_dc_id", &dc_id.to_string()).await
    }

    /// Encrypts `auth_key` under `encryption_key` (bound to `dc_id`) and saves it.
    pub async fn save_auth_key(
        &self,
        dc_id: i32,
        encryption_key: &str,
        auth_key: &[u8],
        now_unix: i64,
    ) -> Result<(), DbError> {
        let _ = now_unix;
        let aad = auth_key_aad(dc_id);
        let blob = keyring_crypto::seal(encryption_key, &aad, auth_key)?;
        match self {
            Self::Memory(m) => m.save_auth_key_blob(dc_id, &blob),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.save_auth_key_blob(dc_id, &blob, now_unix),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.save_auth_key_blob(dc_id, &blob, now_unix).await,
        }
    }

    /// Loads and decrypts the auth key for `dc_id`.
    pub async fn load_auth_key(
        &self,
        dc_id: i32,
        encryption_key: &str,
    ) -> Result<Option<Zeroizing<Vec<u8>>>, DbError> {
        let blob = match self {
            Self::Memory(m) => m.load_auth_key_blob(dc_id)?,
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.load_auth_key_blob(dc_id)?,
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.load_auth_key_blob(dc_id).await?,
        };
        let Some(blob) = blob else {
            return Ok(None);
        };
        let aad = auth_key_aad(dc_id);
        Ok(Some(keyring_crypto::open(encryption_key, &aad, &blob)?))
    }

    /// Lists all datacenter ids that have a stored auth key.
    pub async fn list_auth_key_dcs(&self) -> Result<Vec<i32>, DbError> {
        let blobs = self.list_auth_key_blobs().await?;
        Ok(blobs.into_iter().map(|(dc, _)| dc).collect())
    }

    /// Returns `true` if any stored auth key is encrypted with `ChaCha20-Poly1305`.
    pub async fn has_encrypted_auth_keys(&self) -> Result<bool, DbError> {
        let blobs = self.list_auth_key_blobs().await?;
        Ok(blobs
            .iter()
            .any(|(_, blob)| keyring_crypto::is_encrypted_blob(blob)))
    }

    /// Re-encrypts every stored auth key from `old_key` to `new_key`.
    pub async fn rotate_auth_keys(
        &self,
        old_key: &str,
        new_key: &str,
        now_unix: i64,
    ) -> Result<usize, DbError> {
        let _ = now_unix;
        let blobs = self.list_auth_key_blobs().await?;
        let mut rotated = Vec::with_capacity(blobs.len());
        for (dc_id, blob) in blobs {
            let aad = auth_key_aad(dc_id);
            let next_blob = keyring_crypto::rotate(old_key, new_key, &aad, &blob)?;
            rotated.push((dc_id, next_blob));
        }
        let count = rotated.len();
        for (dc_id, blob) in rotated {
            match self {
                Self::Memory(m) => m.save_auth_key_blob(dc_id, &blob)?,
                #[cfg(feature = "sqlite")]
                Self::Sqlite(s) => s.save_auth_key_blob(dc_id, &blob, now_unix)?,
                #[cfg(feature = "turso")]
                Self::Turso(t) => t.save_auth_key_blob(dc_id, &blob, now_unix).await?,
            }
        }
        Ok(count)
    }

    /// Deletes all stored auth keys (used on log-out).
    pub async fn delete_all_auth_keys(&self) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.delete_all_auth_keys(),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.delete_all_auth_keys(),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.delete_all_auth_keys().await,
        }
    }

    /// Wipes every persisted user-data table (`auth_keys`, `chats`, `users`, `topics`,
    /// `messages`, `message_expiry`, `history_gaps`, `send_queue`, `files`, and non-schema
    /// `meta` rows) and reclaims freed disk pages.
    pub async fn wipe_all(&self) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.wipe_all(),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.wipe_all(),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.wipe_all().await,
        }
    }

    async fn list_auth_key_blobs(&self) -> Result<Vec<(i32, Vec<u8>)>, DbError> {
        match self {
            Self::Memory(m) => m.list_auth_key_blobs(),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.list_auth_key_blobs(),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.list_auth_key_blobs().await,
        }
    }

    /// Inserts or updates a chat record.
    pub async fn upsert_chat(&self, chat: &ChatRecord, now_unix: i64) -> Result<(), DbError> {
        let _ = now_unix;
        match self {
            Self::Memory(m) => m.upsert_chat(chat),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.upsert_chat(chat, now_unix),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.upsert_chat(chat, now_unix).await,
        }
    }

    /// Loads all persisted chats.
    pub async fn load_chats(&self) -> Result<Vec<ChatRecord>, DbError> {
        match self {
            Self::Memory(m) => m.load_chats(),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.load_chats(),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.load_chats().await,
        }
    }

    /// Deletes a chat along with its topics, messages, and gaps.
    pub async fn delete_chat(&self, chat_id: i64) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.delete_chat(chat_id),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.delete_chat(chat_id),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.delete_chat(chat_id).await,
        }
    }

    /// Inserts or updates a user record.
    pub async fn upsert_user(&self, user: &UserRecord, now_unix: i64) -> Result<(), DbError> {
        let _ = now_unix;
        match self {
            Self::Memory(m) => m.upsert_user(user),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.upsert_user(user, now_unix),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.upsert_user(user, now_unix).await,
        }
    }

    /// Loads all persisted users.
    pub async fn load_users(&self) -> Result<Vec<UserRecord>, DbError> {
        match self {
            Self::Memory(m) => m.load_users(),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.load_users(),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.load_users().await,
        }
    }

    /// Inserts or updates a forum topic record.
    pub async fn upsert_topic(&self, topic: &TopicEntry) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.upsert_topic(topic),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.upsert_topic(topic),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.upsert_topic(topic).await,
        }
    }

    /// Loads all persisted topics for `chat_id`.
    pub async fn load_topics(&self, chat_id: i64) -> Result<Vec<TopicEntry>, DbError> {
        match self {
            Self::Memory(m) => m.load_topics(chat_id),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.load_topics(chat_id),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.load_topics(chat_id).await,
        }
    }

    /// Persists a batch of messages for `chat_id` (and optional `topic_id`). Without it, one that
    /// is there already stays in its topic.
    pub async fn upsert_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        messages: &[MessageEntry],
    ) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.upsert_messages(chat_id, topic_id, messages),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.upsert_messages(chat_id, topic_id, messages),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.upsert_messages(chat_id, topic_id, messages).await,
        }
    }

    /// Loads up to `limit` persisted messages for offline reading, ordered oldest to newest.
    ///
    /// When `before_id > 0`, returns only messages strictly older than `before_id`.
    pub async fn load_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        before_id: i64,
        limit: usize,
    ) -> Result<Vec<MessageEntry>, DbError> {
        match self {
            Self::Memory(m) => m.load_messages(chat_id, topic_id, before_id, limit),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.load_messages(chat_id, topic_id, before_id, limit),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.load_messages(chat_id, topic_id, before_id, limit).await,
        }
    }

    /// The persisted messages of `chat_id` among `message_ids`.
    pub async fn load_messages_by_id(
        &self,
        chat_id: i64,
        message_ids: &[i64],
    ) -> Result<Vec<MessageEntry>, DbError> {
        match self {
            Self::Memory(m) => m.load_messages_by_id(chat_id, message_ids),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.load_messages_by_id(chat_id, message_ids),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.load_messages_by_id(chat_id, message_ids).await,
        }
    }

    /// The chats of `message_ids` that aren't channels or supergroups, as `(chat_id, message_id)`:
    /// only in those do message ids belong to the account, and name one message each.
    pub async fn find_account_messages(
        &self,
        message_ids: &[i64],
    ) -> Result<Vec<(i64, i64)>, DbError> {
        match self {
            Self::Memory(m) => m.find_account_messages(message_ids),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.find_account_messages(message_ids),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.find_account_messages(message_ids).await,
        }
    }

    /// The ids of the persisted messages of `chat_id` (and optional `topic_id`) in `range`.
    pub async fn message_ids(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        range: RangeInclusive<i64>,
    ) -> Result<Vec<i64>, DbError> {
        match self {
            Self::Memory(m) => m.message_ids(chat_id, topic_id, range),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.message_ids(chat_id, topic_id, range),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.message_ids(chat_id, topic_id, range).await,
        }
    }

    /// The messages whose auto-delete timer has run out at `now`, as `(chat_id, message_id)`.
    pub async fn expired_messages(&self, now: i64) -> Result<Vec<(i64, i64)>, DbError> {
        match self {
            Self::Memory(m) => m.expired_messages(now),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.expired_messages(now),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.expired_messages(now).await,
        }
    }

    /// Deletes specific messages from `chat_id`.
    pub async fn delete_messages(&self, chat_id: i64, message_ids: &[i64]) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.delete_messages(chat_id, message_ids),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.delete_messages(chat_id, message_ids),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.delete_messages(chat_id, message_ids).await,
        }
    }

    /// Clears the messages and gaps of every chat, and the chats' last messages.
    pub async fn clear_messages(&self) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.clear_messages(),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.clear_messages(),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.clear_messages().await,
        }?;
        for mut chat in self.load_chats().await? {
            if chat.last_message.take().is_some() {
                self.upsert_chat(&chat, 0).await?;
            }
        }
        Ok(())
    }

    /// Clears all messages and gaps for `chat_id`.
    pub async fn clear_chat_messages(&self, chat_id: i64) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.clear_chat_messages(chat_id),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.clear_chat_messages(chat_id),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.clear_chat_messages(chat_id).await,
        }
    }

    /// Searches persisted messages by case-insensitive substring (for offline or fallback search).
    pub async fn search_messages(
        &self,
        chat_id: Option<i64>,
        query: &str,
        limit: usize,
    ) -> Result<Vec<(i64, MessageEntry)>, DbError> {
        match self {
            Self::Memory(m) => m.search_messages(chat_id, query, limit),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.search_messages(chat_id, query, limit),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.search_messages(chat_id, query, limit).await,
        }
    }

    /// Records a history gap to be filled on reconnect or scrollback.
    pub async fn record_history_gap(&self, gap: HistoryGap) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.record_history_gap(gap),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.record_history_gap(gap),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.record_history_gap(gap).await,
        }
    }

    /// Loads pending history gaps for `chat_id` (and optional `topic_id`).
    pub async fn load_history_gaps(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
    ) -> Result<Vec<HistoryGap>, DbError> {
        match self {
            Self::Memory(m) => m.load_history_gaps(chat_id, topic_id),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.load_history_gaps(chat_id, topic_id),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.load_history_gaps(chat_id, topic_id).await,
        }
    }

    /// Marks a history gap as filled.
    pub async fn resolve_history_gap(&self, gap: HistoryGap) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.resolve_history_gap(gap),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.resolve_history_gap(gap),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.resolve_history_gap(gap).await,
        }
    }

    /// Adds a pending outgoing message to the persistent send queue.
    pub async fn enqueue_send(&self, send: &QueuedSend) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.enqueue_send(send),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.enqueue_send(send),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.enqueue_send(send).await,
        }
    }

    /// Updates state, error text, and attempt count for a queued outgoing message.
    pub async fn update_send_state(
        &self,
        local_id: i64,
        state: SendQueueState,
        error: &str,
        attempts: u32,
    ) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.update_send_state(local_id, state, error, attempts),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.update_send_state(local_id, state, error, attempts),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.update_send_state(local_id, state, error, attempts).await,
        }
    }

    /// Removes a confirmed or cancelled send from the queue.
    pub async fn remove_send(&self, local_id: i64) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.remove_send(local_id),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.remove_send(local_id),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.remove_send(local_id).await,
        }
    }

    /// Loads all queued outgoing messages ordered by `local_id`.
    pub async fn load_send_queue(&self) -> Result<Vec<QueuedSend>, DbError> {
        match self {
            Self::Memory(m) => m.load_send_queue(),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.load_send_queue(),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.load_send_queue().await,
        }
    }

    /// Inserts or updates a cached file entry.
    pub async fn upsert_file(&self, file: &CachedFileRecord) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.upsert_file(file),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.upsert_file(file),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.upsert_file(file).await,
        }
    }

    /// Loads one cached file record by `file_id`.
    pub async fn load_file(&self, file_id: i32) -> Result<Option<CachedFileRecord>, DbError> {
        match self {
            Self::Memory(m) => m.load_file(file_id),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.load_file(file_id),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.load_file(file_id).await,
        }
    }

    /// Loads all cached file records, most recently accessed first.
    pub async fn load_all_files(&self) -> Result<Vec<CachedFileRecord>, DbError> {
        match self {
            Self::Memory(m) => m.load_all_files(),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.load_all_files(),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.load_all_files().await,
        }
    }

    /// Removes one cached file record.
    pub async fn delete_file(&self, file_id: i32) -> Result<(), DbError> {
        match self {
            Self::Memory(m) => m.delete_file(file_id),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.delete_file(file_id),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.delete_file(file_id).await,
        }
    }

    /// Removes cached file records for `chat_id` (or all chats when `None`) and returns them.
    pub async fn clear_files_for_chat(
        &self,
        chat_id: Option<i64>,
    ) -> Result<Vec<CachedFileRecord>, DbError> {
        match self {
            Self::Memory(m) => m.clear_files_for_chat(chat_id),
            #[cfg(feature = "sqlite")]
            Self::Sqlite(s) => s.clear_files_for_chat(chat_id),
            #[cfg(feature = "turso")]
            Self::Turso(t) => t.clear_files_for_chat(chat_id).await,
        }
    }
}

fn auth_key_aad(dc_id: i32) -> Vec<u8> {
    format!("dc:{dc_id}").into_bytes()
}
