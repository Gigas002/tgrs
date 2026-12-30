//! Experimental pure-Rust SQLite-compatible storage backend using `turso`.

use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::{Arc, Mutex};

use tgrs_core::model::{ChatRecord, MessageEntry, TopicEntry, UserRecord};
use turso::{Builder, Connection, Database, Row, Value, params};
use zeroize::Zeroizing;

use super::codec::{
    StoredChat, StoredMessage, StoredTopic, StoredUser, chat_aad, chat_list_orders, message_aad,
    open_record_json, rotate_record_json, seal_record_json, send_queue_aad, topic_aad, user_aad,
};
use super::schema::{CLEAR_MESSAGES, DDL_STATEMENTS, SCHEMA_VERSION};
use super::{
    CachedFileRecord, DbError, HistoryGap, MAX_CHANNEL_CHAT_ID, QueuedSend, SendQueueState,
};

/// Persistent storage backed by the experimental pure-Rust `turso` engine.
#[derive(Clone)]
pub struct TursoStorage {
    _db: Arc<Database>,
    conn: Connection,
    tx_lock: Arc<tokio::sync::Mutex<()>>,
    encryption_key: Arc<Mutex<Zeroizing<String>>>,
}

impl std::fmt::Debug for TursoStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TursoStorage")
            .field("encrypted", &!self.key().is_empty())
            .finish_non_exhaustive()
    }
}

impl TursoStorage {
    /// Opens or creates a local Turso database at `path` with restricted Unix permissions.
    pub async fn open(path: impl AsRef<Path>) -> Result<Self, DbError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|e| DbError::Io(e.to_string()))?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }
        let path_str = path
            .to_str()
            .ok_or_else(|| DbError::Io("non-UTF-8 database path".to_owned()))?;
        let db = Builder::new_local(path_str)
            .build()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let storage = Self::init(db).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(storage)
    }

    /// Opens an in-memory Turso database (useful for tests and benchmarks).
    pub async fn open_in_memory() -> Result<Self, DbError> {
        let db = Builder::new_local(":memory:")
            .build()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Self::init(db).await
    }

    async fn init(db: Database) -> Result<Self, DbError> {
        let conn = db.connect().map_err(|e| DbError::Backend(e.to_string()))?;
        for stmt in DDL_STATEMENTS {
            conn.execute(stmt, ())
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
        }
        conn.execute(
            "INSERT OR IGNORE INTO meta (key, value) VALUES ('schema_version', ?1)",
            params![SCHEMA_VERSION.to_string()],
        )
        .await
        .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(Self {
            _db: Arc::new(db),
            conn,
            tx_lock: Arc::new(tokio::sync::Mutex::new(())),
            encryption_key: Arc::new(Mutex::new(Zeroizing::new(String::new()))),
        })
    }

    pub(crate) fn set_encryption_key(&self, key: &str) {
        *self.encryption_key.lock().unwrap() = Zeroizing::new(key.to_owned());
    }

    fn key(&self) -> Zeroizing<String> {
        self.encryption_key.lock().unwrap().clone()
    }

    pub(crate) async fn rotate_record_encryption(
        &self,
        old_key: &str,
        new_key: &str,
    ) -> Result<usize, DbError> {
        let _tx = self.tx_lock.lock().await;
        self.conn
            .execute("BEGIN", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let res: Result<usize, DbError> = async {
            let mut count = 0usize;

            // chats
            let mut chats = Vec::new();
            let mut rows = self
                .conn
                .query("SELECT chat_id, record_json FROM chats", ())
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            while let Some(row) = rows
                .next()
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?
            {
                chats.push((col_i64(&row, 0)?, col_text(&row, 1)?));
            }
            for (cid, raw) in chats {
                let next = rotate_record_json(old_key, new_key, &chat_aad(cid), &raw)?;
                self.conn
                    .execute(
                        "UPDATE chats SET record_json = ?1 WHERE chat_id = ?2",
                        params![next, cid],
                    )
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                count += 1;
            }

            // users
            let mut users = Vec::new();
            let mut rows = self
                .conn
                .query("SELECT user_id, record_json FROM users", ())
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            while let Some(row) = rows
                .next()
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?
            {
                users.push((col_i64(&row, 0)?, col_text(&row, 1)?));
            }
            for (uid, raw) in users {
                let next = rotate_record_json(old_key, new_key, &user_aad(uid), &raw)?;
                self.conn
                    .execute(
                        "UPDATE users SET record_json = ?1 WHERE user_id = ?2",
                        params![next, uid],
                    )
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                count += 1;
            }

            // topics
            let mut topics = Vec::new();
            let mut rows = self
                .conn
                .query("SELECT chat_id, topic_id, record_json FROM topics", ())
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            while let Some(row) = rows
                .next()
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?
            {
                topics.push((
                    col_i64(&row, 0)?,
                    col_i64(&row, 1)? as i32,
                    col_text(&row, 2)?,
                ));
            }
            for (cid, tid, raw) in topics {
                let next = rotate_record_json(old_key, new_key, &topic_aad(cid, tid), &raw)?;
                self.conn
                    .execute(
                        "UPDATE topics SET record_json = ?1 WHERE chat_id = ?2 AND topic_id = ?3",
                        params![next, cid, i64::from(tid)],
                    )
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                count += 1;
            }

            // messages
            let mut messages = Vec::new();
            let mut rows = self
                .conn
                .query("SELECT chat_id, message_id, record_json FROM messages", ())
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            while let Some(row) = rows
                .next()
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?
            {
                messages.push((col_i64(&row, 0)?, col_i64(&row, 1)?, col_text(&row, 2)?));
            }
            for (cid, mid, raw) in messages {
                let next = rotate_record_json(old_key, new_key, &message_aad(cid, mid), &raw)?;
                self.conn
                    .execute(
                        "UPDATE messages SET record_json = ?1 WHERE chat_id = ?2 AND message_id = ?3",
                        params![next, cid, mid],
                    )
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                count += 1;
            }

            // send_queue
            let mut sends = Vec::new();
            let mut rows = self
                .conn
                .query("SELECT local_id, payload_json FROM send_queue", ())
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            while let Some(row) = rows
                .next()
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?
            {
                sends.push((col_i64(&row, 0)?, col_text(&row, 1)?));
            }
            for (lid, raw) in sends {
                let next = rotate_record_json(old_key, new_key, &send_queue_aad(lid), &raw)?;
                let err_col = if new_key.is_empty() {
                    let item: QueuedSend =
                        serde_json::from_str(&next).map_err(|e| DbError::Codec(e.to_string()))?;
                    item.error
                } else {
                    String::new()
                };
                self.conn
                    .execute(
                        "UPDATE send_queue SET payload_json = ?1, error_text = ?2 WHERE local_id = ?3",
                        params![next, err_col, lid],
                    )
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                count += 1;
            }

            Ok(count)
        }
        .await;
        match res {
            Ok(count) => {
                self.conn
                    .execute("COMMIT", ())
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                let _ = self.conn.execute("VACUUM", ()).await;
                self.set_encryption_key(new_key);
                Ok(count)
            }
            Err(err) => {
                let _ = self.conn.execute("ROLLBACK", ()).await;
                Err(err)
            }
        }
    }

    pub(crate) async fn get_meta(&self, key: &str) -> Result<Option<String>, DbError> {
        let mut rows = self
            .conn
            .query("SELECT value FROM meta WHERE key = ?1", params![key])
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        match rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            Some(row) => Ok(Some(col_text(&row, 0)?)),
            None => Ok(None),
        }
    }

    pub(crate) async fn set_meta(&self, key: &str, value: &str) -> Result<(), DbError> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
                params![key, value],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn save_auth_key_blob(
        &self,
        dc_id: i32,
        blob: &[u8],
        now_unix: i64,
    ) -> Result<(), DbError> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO auth_keys (dc_id, key_blob, updated_at) VALUES (?1, ?2, ?3)",
                params![i64::from(dc_id), blob.to_vec(), now_unix],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn load_auth_key_blob(&self, dc_id: i32) -> Result<Option<Vec<u8>>, DbError> {
        let mut rows = self
            .conn
            .query(
                "SELECT key_blob FROM auth_keys WHERE dc_id = ?1",
                params![i64::from(dc_id)],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        match rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            Some(row) => Ok(Some(col_blob(&row, 0)?)),
            None => Ok(None),
        }
    }

    pub(crate) async fn list_auth_key_blobs(&self) -> Result<Vec<(i32, Vec<u8>)>, DbError> {
        let mut rows = self
            .conn
            .query(
                "SELECT dc_id, key_blob FROM auth_keys ORDER BY dc_id ASC",
                (),
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            let dc = col_i64(&row, 0)? as i32;
            let blob = col_blob(&row, 1)?;
            out.push((dc, blob));
        }
        Ok(out)
    }

    pub(crate) async fn delete_all_auth_keys(&self) -> Result<(), DbError> {
        self.conn
            .execute("DELETE FROM auth_keys", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn upsert_chat(
        &self,
        chat: &ChatRecord,
        now_unix: i64,
    ) -> Result<(), DbError> {
        let key = self.key();
        let json = serde_json::to_string(&StoredChat::from(chat))
            .map_err(|e| DbError::Codec(e.to_string()))?;
        let stored = seal_record_json(&key, &chat_aad(chat.id), &json)?;
        let (main_order, archive_order) = chat_list_orders(chat);
        self.conn
            .execute(
                "INSERT OR REPLACE INTO chats (chat_id, record_json, main_order, archive_order, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![chat.id, stored, main_order, archive_order, now_unix],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn load_chats(&self) -> Result<Vec<ChatRecord>, DbError> {
        let key = self.key();
        let mut rows = self
            .conn
            .query("SELECT chat_id, record_json FROM chats", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            let cid = col_i64(&row, 0)?;
            let raw = col_text(&row, 1)?;
            let json = open_record_json(&key, &chat_aad(cid), &raw)?;
            let stored: StoredChat =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            out.push(stored.into());
        }
        Ok(out)
    }

    pub(crate) async fn delete_chat(&self, chat_id: i64) -> Result<(), DbError> {
        let _tx = self.tx_lock.lock().await;
        self.conn
            .execute("BEGIN", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let res: Result<(), DbError> = async {
            for sql in [
                "DELETE FROM chats WHERE chat_id = ?1",
                "DELETE FROM topics WHERE chat_id = ?1",
                "DELETE FROM messages WHERE chat_id = ?1",
                "DELETE FROM message_expiry WHERE chat_id = ?1",
                "DELETE FROM history_gaps WHERE chat_id = ?1",
                "DELETE FROM send_queue WHERE chat_id = ?1",
            ] {
                self.conn
                    .execute(sql, params![chat_id])
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
            }
            Ok(())
        }
        .await;
        match res {
            Ok(()) => {
                self.conn
                    .execute("COMMIT", ())
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                Ok(())
            }
            Err(err) => {
                let _ = self.conn.execute("ROLLBACK", ()).await;
                Err(err)
            }
        }
    }

    pub(crate) async fn wipe_all(&self) -> Result<(), DbError> {
        let _tx = self.tx_lock.lock().await;
        self.conn
            .execute("BEGIN", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let res: Result<(), DbError> = async {
            for table in [
                "auth_keys",
                "chats",
                "users",
                "topics",
                "messages",
                "message_expiry",
                "history_gaps",
                "send_queue",
                "files",
            ] {
                self.conn
                    .execute(&format!("DELETE FROM {table}"), ())
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
            }
            self.conn
                .execute("DELETE FROM meta WHERE key != 'schema_version'", ())
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            Ok(())
        }
        .await;
        match res {
            Ok(()) => {
                self.conn
                    .execute("COMMIT", ())
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                let _ = self.conn.execute("VACUUM", ()).await;
                Ok(())
            }
            Err(err) => {
                let _ = self.conn.execute("ROLLBACK", ()).await;
                Err(err)
            }
        }
    }

    pub(crate) async fn upsert_user(
        &self,
        user: &UserRecord,
        now_unix: i64,
    ) -> Result<(), DbError> {
        let key = self.key();
        let json = serde_json::to_string(&StoredUser::from(user))
            .map_err(|e| DbError::Codec(e.to_string()))?;
        let stored = seal_record_json(&key, &user_aad(user.id), &json)?;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO users (user_id, record_json, updated_at) VALUES (?1, ?2, ?3)",
                params![user.id, stored, now_unix],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn load_users(&self) -> Result<Vec<UserRecord>, DbError> {
        let key = self.key();
        let mut rows = self
            .conn
            .query("SELECT user_id, record_json FROM users", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            let uid = col_i64(&row, 0)?;
            let raw = col_text(&row, 1)?;
            let json = open_record_json(&key, &user_aad(uid), &raw)?;
            let stored: StoredUser =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            out.push(stored.into());
        }
        Ok(out)
    }

    pub(crate) async fn upsert_topic(&self, topic: &TopicEntry) -> Result<(), DbError> {
        let key = self.key();
        let json = serde_json::to_string(&StoredTopic::from(topic))
            .map_err(|e| DbError::Codec(e.to_string()))?;
        let stored = seal_record_json(&key, &topic_aad(topic.chat_id, topic.topic_id), &json)?;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO topics (chat_id, topic_id, record_json) VALUES (?1, ?2, ?3)",
                params![topic.chat_id, i64::from(topic.topic_id), stored],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn load_topics(&self, chat_id: i64) -> Result<Vec<TopicEntry>, DbError> {
        let key = self.key();
        let mut rows = self
            .conn
            .query(
                "SELECT topic_id, record_json FROM topics WHERE chat_id = ?1",
                params![chat_id],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            let tid = col_i64(&row, 0)? as i32;
            let raw = col_text(&row, 1)?;
            let json = open_record_json(&key, &topic_aad(chat_id, tid), &raw)?;
            let stored: StoredTopic =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            out.push(stored.into());
        }
        Ok(out)
    }

    pub(crate) async fn upsert_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        messages: &[MessageEntry],
    ) -> Result<(), DbError> {
        if messages.is_empty() {
            return Ok(());
        }
        let key = self.key();
        let tid = i64::from(topic_id.unwrap_or(0));
        let _tx = self.tx_lock.lock().await;
        self.conn
            .execute("BEGIN", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let res: Result<(), DbError> = async {
            let mut stmt = self
                .conn
                .prepare_cached(
                    "INSERT OR REPLACE INTO messages (chat_id, topic_id, message_id, timestamp, record_json)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            for msg in messages {
                let json = serde_json::to_string(&StoredMessage::from(msg))
                    .map_err(|e| DbError::Codec(e.to_string()))?;
                let stored = seal_record_json(&key, &message_aad(chat_id, msg.id()), &json)?;
                stmt.execute(params![
                    chat_id,
                    tid,
                    msg.id(),
                    i64::from(msg.timestamp()),
                    stored
                ])
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
                if let Some(expires_at) = msg.expires_at() {
                    self.conn
                        .execute(
                            "INSERT OR REPLACE INTO message_expiry (chat_id, message_id, expires_at)
                             VALUES (?1, ?2, ?3)",
                            params![chat_id, msg.id(), i64::from(expires_at)],
                        )
                        .await
                        .map_err(|e| DbError::Backend(e.to_string()))?;
                }
            }
            Ok(())
        }
        .await;
        match res {
            Ok(()) => {
                self.conn
                    .execute("COMMIT", ())
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                Ok(())
            }
            Err(err) => {
                let _ = self.conn.execute("ROLLBACK", ()).await;
                Err(err)
            }
        }
    }

    pub(crate) async fn load_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        before_id: i64,
        limit: usize,
    ) -> Result<Vec<MessageEntry>, DbError> {
        let key = self.key();
        let limit_i64 = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut rows = match (topic_id, before_id > 0) {
            (Some(tid), true) => self
                .conn
                .query(
                    "SELECT message_id, record_json FROM messages
                     WHERE chat_id = ?1 AND topic_id = ?2 AND message_id < ?3
                     ORDER BY message_id DESC LIMIT ?4",
                    params![chat_id, i64::from(tid), before_id, limit_i64],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
            (Some(tid), false) => self
                .conn
                .query(
                    "SELECT message_id, record_json FROM messages
                     WHERE chat_id = ?1 AND topic_id = ?2
                     ORDER BY message_id DESC LIMIT ?3",
                    params![chat_id, i64::from(tid), limit_i64],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
            (None, true) => self
                .conn
                .query(
                    "SELECT message_id, record_json FROM messages
                     WHERE chat_id = ?1 AND message_id < ?2
                     ORDER BY message_id DESC LIMIT ?3",
                    params![chat_id, before_id, limit_i64],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
            (None, false) => self
                .conn
                .query(
                    "SELECT message_id, record_json FROM messages
                     WHERE chat_id = ?1
                     ORDER BY message_id DESC LIMIT ?2",
                    params![chat_id, limit_i64],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
        };
        let mut raw = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            raw.push((col_i64(&row, 0)?, col_text(&row, 1)?));
        }
        raw.reverse();
        let mut out = Vec::with_capacity(raw.len());
        for (mid, blob) in raw {
            let json = open_record_json(&key, &message_aad(chat_id, mid), &blob)?;
            let stored: StoredMessage =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            out.push(stored.into());
        }
        Ok(out)
    }

    pub(crate) async fn load_messages_by_id(
        &self,
        chat_id: i64,
        message_ids: &[i64],
    ) -> Result<Vec<MessageEntry>, DbError> {
        let key = self.key();
        let mut out = Vec::new();
        for &id in message_ids {
            let mut rows = self
                .conn
                .query(
                    "SELECT record_json FROM messages WHERE chat_id = ?1 AND message_id = ?2",
                    params![chat_id, id],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            while let Some(row) = rows
                .next()
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?
            {
                let blob = col_text(&row, 0)?;
                let json = open_record_json(&key, &message_aad(chat_id, id), &blob)?;
                let stored: StoredMessage =
                    serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
                out.push(stored.into());
            }
        }
        Ok(out)
    }

    pub(crate) async fn find_account_messages(
        &self,
        message_ids: &[i64],
    ) -> Result<Vec<(i64, i64)>, DbError> {
        let mut out = Vec::new();
        for &id in message_ids {
            let mut rows = self
                .conn
                .query(
                    "SELECT chat_id FROM messages WHERE message_id = ?1 AND chat_id > ?2",
                    params![id, MAX_CHANNEL_CHAT_ID],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            while let Some(row) = rows
                .next()
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?
            {
                out.push((col_i64(&row, 0)?, id));
            }
        }
        Ok(out)
    }

    pub(crate) async fn message_ids(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        range: RangeInclusive<i64>,
    ) -> Result<Vec<i64>, DbError> {
        let mut rows = self
            .conn
            .query(
                "SELECT message_id FROM messages WHERE chat_id = ?1
                 AND message_id BETWEEN ?2 AND ?3 AND (?4 IS NULL OR topic_id = ?4)
                 ORDER BY message_id",
                params![
                    chat_id,
                    *range.start(),
                    *range.end(),
                    topic_id.map(i64::from)
                ],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            out.push(col_i64(&row, 0)?);
        }
        Ok(out)
    }

    pub(crate) async fn expired_messages(&self, now: i64) -> Result<Vec<(i64, i64)>, DbError> {
        let mut rows = self
            .conn
            .query(
                "SELECT chat_id, message_id FROM message_expiry WHERE expires_at <= ?1",
                params![now],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            out.push((col_i64(&row, 0)?, col_i64(&row, 1)?));
        }
        Ok(out)
    }

    pub(crate) async fn delete_messages(
        &self,
        chat_id: i64,
        message_ids: &[i64],
    ) -> Result<(), DbError> {
        if message_ids.is_empty() {
            return Ok(());
        }
        let _tx = self.tx_lock.lock().await;
        self.conn
            .execute("BEGIN", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let res: Result<(), DbError> = async {
            for &mid in message_ids {
                for sql in [
                    "DELETE FROM messages WHERE chat_id = ?1 AND message_id = ?2",
                    "DELETE FROM message_expiry WHERE chat_id = ?1 AND message_id = ?2",
                ] {
                    self.conn
                        .execute(sql, params![chat_id, mid])
                        .await
                        .map_err(|e| DbError::Backend(e.to_string()))?;
                }
            }
            Ok(())
        }
        .await;
        match res {
            Ok(()) => {
                self.conn
                    .execute("COMMIT", ())
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                Ok(())
            }
            Err(err) => {
                let _ = self.conn.execute("ROLLBACK", ()).await;
                Err(err)
            }
        }
    }

    pub(crate) async fn clear_messages(&self) -> Result<(), DbError> {
        let _tx = self.tx_lock.lock().await;
        self.conn
            .execute_batch(CLEAR_MESSAGES)
            .await
            .map_err(|e| DbError::Backend(e.to_string()))
    }

    pub(crate) async fn clear_chat_messages(&self, chat_id: i64) -> Result<(), DbError> {
        let _tx = self.tx_lock.lock().await;
        self.conn
            .execute("BEGIN", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let res: Result<(), DbError> = async {
            for sql in [
                "DELETE FROM messages WHERE chat_id = ?1",
                "DELETE FROM message_expiry WHERE chat_id = ?1",
                "DELETE FROM history_gaps WHERE chat_id = ?1",
            ] {
                self.conn
                    .execute(sql, params![chat_id])
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
            }
            Ok(())
        }
        .await;
        match res {
            Ok(()) => {
                self.conn
                    .execute("COMMIT", ())
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                Ok(())
            }
            Err(err) => {
                let _ = self.conn.execute("ROLLBACK", ()).await;
                Err(err)
            }
        }
    }

    pub(crate) async fn search_messages(
        &self,
        chat_id: Option<i64>,
        query: &str,
        limit: usize,
    ) -> Result<Vec<(i64, MessageEntry)>, DbError> {
        if limit == 0 {
            return Ok(Vec::new());
        }
        let key = self.key();
        let needle = query.to_lowercase();
        let mut rows = match chat_id {
            Some(cid) => self
                .conn
                .query(
                    "SELECT chat_id, message_id, record_json FROM messages WHERE chat_id = ?1 ORDER BY message_id DESC",
                    params![cid],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
            None => self
                .conn
                .query(
                    "SELECT chat_id, message_id, record_json FROM messages ORDER BY timestamp DESC, message_id DESC",
                    (),
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
        };
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            let cid = col_i64(&row, 0)?;
            let mid = col_i64(&row, 1)?;
            let blob = col_text(&row, 2)?;
            let json = open_record_json(&key, &message_aad(cid, mid), &blob)?;
            let stored: StoredMessage =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            let entry: MessageEntry = stored.into();
            if entry
                .message_content_to_string()
                .to_lowercase()
                .contains(&needle)
            {
                out.push((cid, entry));
                if out.len() >= limit {
                    break;
                }
            }
        }
        Ok(out)
    }

    pub(crate) async fn record_history_gap(&self, gap: HistoryGap) -> Result<(), DbError> {
        self.conn
            .execute(
                "INSERT OR IGNORE INTO history_gaps (chat_id, topic_id, min_id, max_id) VALUES (?1, ?2, ?3, ?4)",
                params![gap.chat_id, i64::from(gap.topic_id), gap.min_id, gap.max_id],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn load_history_gaps(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
    ) -> Result<Vec<HistoryGap>, DbError> {
        let mut rows = match topic_id {
            Some(tid) => self
                .conn
                .query(
                    "SELECT chat_id, topic_id, min_id, max_id FROM history_gaps
                     WHERE chat_id = ?1 AND topic_id = ?2 ORDER BY min_id ASC",
                    params![chat_id, i64::from(tid)],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
            None => self
                .conn
                .query(
                    "SELECT chat_id, topic_id, min_id, max_id FROM history_gaps
                     WHERE chat_id = ?1 ORDER BY min_id ASC",
                    params![chat_id],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
        };
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            out.push(HistoryGap {
                chat_id: col_i64(&row, 0)?,
                topic_id: col_i64(&row, 1)? as i32,
                min_id: col_i64(&row, 2)?,
                max_id: col_i64(&row, 3)?,
            });
        }
        Ok(out)
    }

    pub(crate) async fn resolve_history_gap(&self, gap: HistoryGap) -> Result<(), DbError> {
        self.conn
            .execute(
                "DELETE FROM history_gaps WHERE chat_id = ?1 AND topic_id = ?2 AND min_id = ?3 AND max_id = ?4",
                params![gap.chat_id, i64::from(gap.topic_id), gap.min_id, gap.max_id],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn enqueue_send(&self, send: &QueuedSend) -> Result<(), DbError> {
        let key = self.key();
        let payload = serde_json::to_string(send).map_err(|e| DbError::Codec(e.to_string()))?;
        let stored = seal_record_json(&key, &send_queue_aad(send.local_id), &payload)?;
        let err_col = if key.is_empty() {
            send.error.as_str()
        } else {
            ""
        };
        self.conn
            .execute(
                "INSERT OR REPLACE INTO send_queue
                 (local_id, chat_id, topic_id, payload_json, state, error_text, created_at, attempts)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    send.local_id,
                    send.chat_id,
                    i64::from(send.topic_id.unwrap_or(0)),
                    stored,
                    send.state.as_str(),
                    err_col,
                    send.created_at,
                    i64::from(send.attempts),
                ],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn update_send_state(
        &self,
        local_id: i64,
        state: SendQueueState,
        error: &str,
        attempts: u32,
    ) -> Result<(), DbError> {
        let key = self.key();
        let mut rows = self
            .conn
            .query(
                "SELECT payload_json FROM send_queue WHERE local_id = ?1",
                params![local_id],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        if let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            let blob = col_text(&row, 0)?;
            let aad = send_queue_aad(local_id);
            let json = open_record_json(&key, &aad, &blob)?;
            let mut item: QueuedSend =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            item.state = state;
            item.error = error.to_owned();
            item.attempts = attempts;
            let updated =
                serde_json::to_string(&item).map_err(|e| DbError::Codec(e.to_string()))?;
            let stored = seal_record_json(&key, &aad, &updated)?;
            let err_col = if key.is_empty() { error } else { "" };
            self.conn
                .execute(
                    "UPDATE send_queue SET payload_json = ?1, state = ?2, error_text = ?3, attempts = ?4
                     WHERE local_id = ?5",
                    params![stored, state.as_str(), err_col, i64::from(attempts), local_id],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
        }
        Ok(())
    }

    pub(crate) async fn remove_send(&self, local_id: i64) -> Result<(), DbError> {
        self.conn
            .execute(
                "DELETE FROM send_queue WHERE local_id = ?1",
                params![local_id],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn load_send_queue(&self) -> Result<Vec<QueuedSend>, DbError> {
        let key = self.key();
        let mut rows = self
            .conn
            .query(
                "SELECT local_id, payload_json FROM send_queue ORDER BY local_id ASC",
                (),
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            let lid = col_i64(&row, 0)?;
            let blob = col_text(&row, 1)?;
            let json = open_record_json(&key, &send_queue_aad(lid), &blob)?;
            let item: QueuedSend =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            out.push(item);
        }
        Ok(out)
    }

    pub(crate) async fn upsert_file(&self, file: &CachedFileRecord) -> Result<(), DbError> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO files
                 (file_id, chat_id, local_path, size, downloaded_size, completed, last_accessed)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    i64::from(file.file_id),
                    file.chat_id,
                    file.local_path.as_str(),
                    file.size,
                    file.downloaded_size,
                    i64::from(file.completed),
                    file.last_accessed,
                ],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn load_file(
        &self,
        file_id: i32,
    ) -> Result<Option<CachedFileRecord>, DbError> {
        let mut rows = self
            .conn
            .query(
                "SELECT file_id, chat_id, local_path, size, downloaded_size, completed, last_accessed
                 FROM files WHERE file_id = ?1",
                params![i64::from(file_id)],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        match rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            Some(row) => Ok(Some(row_to_cached_file(&row)?)),
            None => Ok(None),
        }
    }

    pub(crate) async fn load_all_files(&self) -> Result<Vec<CachedFileRecord>, DbError> {
        let mut rows = self
            .conn
            .query(
                "SELECT file_id, chat_id, local_path, size, downloaded_size, completed, last_accessed
                 FROM files ORDER BY last_accessed DESC",
                (),
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            out.push(row_to_cached_file(&row)?);
        }
        Ok(out)
    }

    pub(crate) async fn delete_file(&self, file_id: i32) -> Result<(), DbError> {
        self.conn
            .execute(
                "DELETE FROM files WHERE file_id = ?1",
                params![i64::from(file_id)],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn clear_files_for_chat(
        &self,
        chat_id: Option<i64>,
    ) -> Result<Vec<CachedFileRecord>, DbError> {
        let all = self.load_all_files().await?;
        let removed: Vec<CachedFileRecord> = all
            .into_iter()
            .filter(|f| chat_id.is_none_or(|cid| f.chat_id == cid))
            .collect();
        match chat_id {
            Some(cid) => {
                self.conn
                    .execute("DELETE FROM files WHERE chat_id = ?1", params![cid])
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
            }
            None => {
                self.conn
                    .execute("DELETE FROM files", ())
                    .await
                    .map_err(|e| DbError::Backend(e.to_string()))?;
            }
        }
        Ok(removed)
    }
}

fn col_i64(row: &Row, idx: usize) -> Result<i64, DbError> {
    match row
        .get_value(idx)
        .map_err(|e| DbError::Backend(e.to_string()))?
    {
        Value::Integer(v) => Ok(v),
        other => Err(DbError::Codec(format!(
            "expected INTEGER at {idx}, got {other:?}"
        ))),
    }
}

fn col_text(row: &Row, idx: usize) -> Result<String, DbError> {
    match row
        .get_value(idx)
        .map_err(|e| DbError::Backend(e.to_string()))?
    {
        Value::Text(v) => Ok(v),
        other => Err(DbError::Codec(format!(
            "expected TEXT at {idx}, got {other:?}"
        ))),
    }
}

fn col_blob(row: &Row, idx: usize) -> Result<Vec<u8>, DbError> {
    match row
        .get_value(idx)
        .map_err(|e| DbError::Backend(e.to_string()))?
    {
        Value::Blob(v) => Ok(v),
        other => Err(DbError::Codec(format!(
            "expected BLOB at {idx}, got {other:?}"
        ))),
    }
}

fn row_to_cached_file(row: &Row) -> Result<CachedFileRecord, DbError> {
    Ok(CachedFileRecord {
        file_id: col_i64(row, 0)? as i32,
        chat_id: col_i64(row, 1)?,
        local_path: col_text(row, 2)?,
        size: col_i64(row, 3)?,
        downloaded_size: col_i64(row, 4)?,
        completed: col_i64(row, 5)? != 0,
        last_accessed: col_i64(row, 6)?,
    })
}
