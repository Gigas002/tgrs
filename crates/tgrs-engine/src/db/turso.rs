//! Experimental pure-Rust SQLite-compatible storage backend using `turso`.

use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::Arc;

use tgrs_core::model::{ChatRecord, MessageEntry, TopicEntry, UserRecord};
use turso::{Builder, Connection, Database, Row, Value, params};

use super::codec::{StoredChat, StoredMessage, StoredTopic, StoredUser, chat_list_orders};
use super::schema::{CLEAR_MESSAGES, DDL_STATEMENTS, SCHEMA_VERSION};
use super::{
    CachedFileRecord, DbError, HistoryGap, MAX_CHANNEL_CHAT_ID, QueuedSend, SendQueueState,
};

/// Persistent storage backed by the experimental pure-Rust `turso` engine.
#[derive(Clone)]
pub struct TursoStorage {
    _db: Arc<Database>,
    conn: Connection,
}

impl std::fmt::Debug for TursoStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TursoStorage").finish_non_exhaustive()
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
        })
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
        let json = serde_json::to_string(&StoredChat::from(chat))
            .map_err(|e| DbError::Codec(e.to_string()))?;
        let (main_order, archive_order) = chat_list_orders(chat);
        self.conn
            .execute(
                "INSERT OR REPLACE INTO chats (chat_id, record_json, main_order, archive_order, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5)",
                params![chat.id, json, main_order, archive_order, now_unix],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn load_chats(&self) -> Result<Vec<ChatRecord>, DbError> {
        let mut rows = self
            .conn
            .query("SELECT record_json FROM chats", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            let json = col_text(&row, 0)?;
            let stored: StoredChat =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            out.push(stored.into());
        }
        Ok(out)
    }

    pub(crate) async fn delete_chat(&self, chat_id: i64) -> Result<(), DbError> {
        self.conn
            .execute("BEGIN", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let res: Result<(), DbError> = async {
            self.conn
                .execute("DELETE FROM chats WHERE chat_id = ?1", params![chat_id])
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            self.conn
                .execute("DELETE FROM topics WHERE chat_id = ?1", params![chat_id])
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            self.conn
                .execute("DELETE FROM messages WHERE chat_id = ?1", params![chat_id])
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?;
            self.conn
                .execute(
                    "DELETE FROM history_gaps WHERE chat_id = ?1",
                    params![chat_id],
                )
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
        let json = serde_json::to_string(&StoredUser::from(user))
            .map_err(|e| DbError::Codec(e.to_string()))?;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO users (user_id, record_json, updated_at) VALUES (?1, ?2, ?3)",
                params![user.id, json, now_unix],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn load_users(&self) -> Result<Vec<UserRecord>, DbError> {
        let mut rows = self
            .conn
            .query("SELECT record_json FROM users", ())
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        while let Some(row) = rows
            .next()
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?
        {
            let json = col_text(&row, 0)?;
            let stored: StoredUser =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            out.push(stored.into());
        }
        Ok(out)
    }

    pub(crate) async fn upsert_topic(&self, topic: &TopicEntry) -> Result<(), DbError> {
        let json = serde_json::to_string(&StoredTopic::from(topic))
            .map_err(|e| DbError::Codec(e.to_string()))?;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO topics (chat_id, topic_id, record_json) VALUES (?1, ?2, ?3)",
                params![topic.chat_id, i64::from(topic.topic_id), json],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn load_topics(&self, chat_id: i64) -> Result<Vec<TopicEntry>, DbError> {
        let mut rows = self
            .conn
            .query(
                "SELECT record_json FROM topics WHERE chat_id = ?1",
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
            let json = col_text(&row, 0)?;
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
        let tid = i64::from(topic_id.unwrap_or(0));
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
                stmt.execute(params![chat_id, tid, msg.id(), i64::from(msg.timestamp()), json])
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
        let limit_i64 = i64::try_from(limit).unwrap_or(i64::MAX);
        let mut rows = match (topic_id, before_id > 0) {
            (Some(tid), true) => self
                .conn
                .query(
                    "SELECT record_json FROM messages
                     WHERE chat_id = ?1 AND topic_id = ?2 AND message_id < ?3
                     ORDER BY message_id DESC LIMIT ?4",
                    params![chat_id, i64::from(tid), before_id, limit_i64],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
            (Some(tid), false) => self
                .conn
                .query(
                    "SELECT record_json FROM messages
                     WHERE chat_id = ?1 AND topic_id = ?2
                     ORDER BY message_id DESC LIMIT ?3",
                    params![chat_id, i64::from(tid), limit_i64],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
            (None, true) => self
                .conn
                .query(
                    "SELECT record_json FROM messages
                     WHERE chat_id = ?1 AND message_id < ?2
                     ORDER BY message_id DESC LIMIT ?3",
                    params![chat_id, before_id, limit_i64],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
            (None, false) => self
                .conn
                .query(
                    "SELECT record_json FROM messages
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
            raw.push(col_text(&row, 0)?);
        }
        raw.reverse();
        let mut out = Vec::with_capacity(raw.len());
        for json in raw {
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
                let stored: StoredMessage = serde_json::from_str(&col_text(&row, 0)?)
                    .map_err(|e| DbError::Codec(e.to_string()))?;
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

    pub(crate) async fn clear_messages(&self) -> Result<(), DbError> {
        self.conn
            .execute_batch(CLEAR_MESSAGES)
            .await
            .map_err(|e| DbError::Backend(e.to_string()))
    }

    pub(crate) async fn clear_chat_messages(&self, chat_id: i64) -> Result<(), DbError> {
        self.conn
            .execute("DELETE FROM messages WHERE chat_id = ?1", params![chat_id])
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        self.conn
            .execute(
                "DELETE FROM history_gaps WHERE chat_id = ?1",
                params![chat_id],
            )
            .await
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) async fn search_messages(
        &self,
        chat_id: Option<i64>,
        query: &str,
        limit: usize,
    ) -> Result<Vec<(i64, MessageEntry)>, DbError> {
        let needle = query.to_lowercase();
        let mut rows = match chat_id {
            Some(cid) => self
                .conn
                .query(
                    "SELECT chat_id, record_json FROM messages WHERE chat_id = ?1 ORDER BY message_id DESC",
                    params![cid],
                )
                .await
                .map_err(|e| DbError::Backend(e.to_string()))?,
            None => self
                .conn
                .query(
                    "SELECT chat_id, record_json FROM messages ORDER BY timestamp DESC, message_id DESC",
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
            let json = col_text(&row, 1)?;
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
        let payload = serde_json::to_string(send).map_err(|e| DbError::Codec(e.to_string()))?;
        self.conn
            .execute(
                "INSERT OR REPLACE INTO send_queue
                 (local_id, chat_id, topic_id, payload_json, state, error_text, created_at, attempts)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    send.local_id,
                    send.chat_id,
                    i64::from(send.topic_id.unwrap_or(0)),
                    payload,
                    send.state.as_str(),
                    send.error.as_str(),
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
            let json = col_text(&row, 0)?;
            let mut item: QueuedSend =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            item.state = state;
            item.error = error.to_owned();
            item.attempts = attempts;
            let updated =
                serde_json::to_string(&item).map_err(|e| DbError::Codec(e.to_string()))?;
            self.conn
                .execute(
                    "UPDATE send_queue SET payload_json = ?1, state = ?2, error_text = ?3, attempts = ?4
                     WHERE local_id = ?5",
                    params![updated, state.as_str(), error, i64::from(attempts), local_id],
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
        let mut rows = self
            .conn
            .query(
                "SELECT payload_json FROM send_queue ORDER BY local_id ASC",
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
            let json = col_text(&row, 0)?;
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
