//! SQLite storage backend (`rusqlite`, linked against system `libsqlite3`).

use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::{Arc, Mutex};

use rusqlite::{Connection, OptionalExtension, params};
use tgrs_core::model::{ChatRecord, MessageEntry, TopicEntry, UserRecord};
use zeroize::Zeroizing;

use super::codec::{
    StoredChat, StoredMessage, StoredTopic, StoredUser, chat_aad, chat_list_orders, message_aad,
    open_record_json, rotate_record_json, seal_record_json, send_queue_aad, topic_aad, user_aad,
};
use super::schema::{CLEAR_MESSAGES, DDL_STATEMENTS, SCHEMA_VERSION};
use super::{
    CachedFileRecord, DbError, HistoryGap, MAX_CHANNEL_CHAT_ID, QueuedSend, SendQueueState,
};

/// Persistent SQLite storage backed by system `libsqlite3`.
#[derive(Clone)]
pub struct SqliteStorage {
    conn: Arc<Mutex<Connection>>,
    encryption_key: Arc<Mutex<Zeroizing<String>>>,
}

impl std::fmt::Debug for SqliteStorage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SqliteStorage")
            .field("encrypted", &!self.key().is_empty())
            .finish_non_exhaustive()
    }
}

impl SqliteStorage {
    /// Opens or creates `path`, enables WAL mode, restricts permissions to `0600`
    /// on Unix, and applies schema DDL.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, DbError> {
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
        let conn = Connection::open(path).map_err(|e| DbError::Backend(e.to_string()))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
        }
        let storage = Self::init(conn)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let perms = std::fs::Permissions::from_mode(0o600);
            for suffix in ["-wal", "-shm"] {
                let mut sidecar = path.as_os_str().to_os_string();
                sidecar.push(suffix);
                let sidecar = std::path::PathBuf::from(sidecar);
                if sidecar.exists() {
                    let _ = std::fs::set_permissions(&sidecar, perms.clone());
                }
            }
        }
        Ok(storage)
    }

    /// Opens an in-memory SQLite database (useful for tests and benchmarks).
    pub fn open_in_memory() -> Result<Self, DbError> {
        let conn = Connection::open_in_memory().map_err(|e| DbError::Backend(e.to_string()))?;
        Self::init(conn)
    }

    fn init(conn: Connection) -> Result<Self, DbError> {
        conn.pragma_update(None, "journal_mode", "WAL")
            .map_err(|e| DbError::Backend(e.to_string()))?;
        conn.pragma_update(None, "synchronous", "NORMAL")
            .map_err(|e| DbError::Backend(e.to_string()))?;
        conn.pragma_update(None, "foreign_keys", "ON")
            .map_err(|e| DbError::Backend(e.to_string()))?;
        conn.busy_timeout(std::time::Duration::from_secs(5))
            .map_err(|e| DbError::Backend(e.to_string()))?;

        for stmt in DDL_STATEMENTS {
            conn.execute(stmt, [])
                .map_err(|e| DbError::Backend(e.to_string()))?;
        }
        conn.execute(
            "INSERT OR IGNORE INTO meta (key, value) VALUES ('schema_version', ?1)",
            params![SCHEMA_VERSION.to_string()],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;

        Ok(Self {
            conn: Arc::new(Mutex::new(conn)),
            encryption_key: Arc::new(Mutex::new(Zeroizing::new(String::new()))),
        })
    }

    pub(crate) fn set_encryption_key(&self, key: &str) {
        *self.encryption_key.lock().unwrap() = Zeroizing::new(key.to_owned());
    }

    fn key(&self) -> Zeroizing<String> {
        self.encryption_key.lock().unwrap().clone()
    }

    pub(crate) fn rotate_record_encryption(
        &self,
        old_key: &str,
        new_key: &str,
    ) -> Result<usize, DbError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn
            .transaction()
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut count = 0usize;

        // chats
        let chats: Vec<(i64, String)> = {
            let mut stmt = tx
                .prepare("SELECT chat_id, record_json FROM chats")
                .map_err(|e| DbError::Backend(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|e| DbError::Backend(e.to_string()))?;
            rows.collect::<Result<_, _>>()
                .map_err(|e| DbError::Backend(e.to_string()))?
        };
        for (cid, raw) in chats {
            let next = rotate_record_json(old_key, new_key, &chat_aad(cid), &raw)?;
            tx.execute(
                "UPDATE chats SET record_json = ?1 WHERE chat_id = ?2",
                params![next, cid],
            )
            .map_err(|e| DbError::Backend(e.to_string()))?;
            count += 1;
        }

        // users
        let users: Vec<(i64, String)> = {
            let mut stmt = tx
                .prepare("SELECT user_id, record_json FROM users")
                .map_err(|e| DbError::Backend(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|e| DbError::Backend(e.to_string()))?;
            rows.collect::<Result<_, _>>()
                .map_err(|e| DbError::Backend(e.to_string()))?
        };
        for (uid, raw) in users {
            let next = rotate_record_json(old_key, new_key, &user_aad(uid), &raw)?;
            tx.execute(
                "UPDATE users SET record_json = ?1 WHERE user_id = ?2",
                params![next, uid],
            )
            .map_err(|e| DbError::Backend(e.to_string()))?;
            count += 1;
        }

        // topics
        let topics: Vec<(i64, i32, String)> = {
            let mut stmt = tx
                .prepare("SELECT chat_id, topic_id, record_json FROM topics")
                .map_err(|e| DbError::Backend(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(|e| DbError::Backend(e.to_string()))?;
            rows.collect::<Result<_, _>>()
                .map_err(|e| DbError::Backend(e.to_string()))?
        };
        for (cid, tid, raw) in topics {
            let next = rotate_record_json(old_key, new_key, &topic_aad(cid, tid), &raw)?;
            tx.execute(
                "UPDATE topics SET record_json = ?1 WHERE chat_id = ?2 AND topic_id = ?3",
                params![next, cid, tid],
            )
            .map_err(|e| DbError::Backend(e.to_string()))?;
            count += 1;
        }

        // messages
        let messages: Vec<(i64, i64, String)> = {
            let mut stmt = tx
                .prepare("SELECT chat_id, message_id, record_json FROM messages")
                .map_err(|e| DbError::Backend(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .map_err(|e| DbError::Backend(e.to_string()))?;
            rows.collect::<Result<_, _>>()
                .map_err(|e| DbError::Backend(e.to_string()))?
        };
        for (cid, mid, raw) in messages {
            let next = rotate_record_json(old_key, new_key, &message_aad(cid, mid), &raw)?;
            tx.execute(
                "UPDATE messages SET record_json = ?1 WHERE chat_id = ?2 AND message_id = ?3",
                params![next, cid, mid],
            )
            .map_err(|e| DbError::Backend(e.to_string()))?;
            count += 1;
        }

        // send_queue
        let sends: Vec<(i64, String)> = {
            let mut stmt = tx
                .prepare("SELECT local_id, payload_json FROM send_queue")
                .map_err(|e| DbError::Backend(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
                .map_err(|e| DbError::Backend(e.to_string()))?;
            rows.collect::<Result<_, _>>()
                .map_err(|e| DbError::Backend(e.to_string()))?
        };
        for (lid, raw) in sends {
            let next = rotate_record_json(old_key, new_key, &send_queue_aad(lid), &raw)?;
            let err_col = if new_key.is_empty() {
                let item: QueuedSend =
                    serde_json::from_str(&next).map_err(|e| DbError::Codec(e.to_string()))?;
                item.error
            } else {
                String::new()
            };
            tx.execute(
                "UPDATE send_queue SET payload_json = ?1, error_text = ?2 WHERE local_id = ?3",
                params![next, err_col, lid],
            )
            .map_err(|e| DbError::Backend(e.to_string()))?;
            count += 1;
        }

        tx.commit().map_err(|e| DbError::Backend(e.to_string()))?;
        // Reclaim freed pages & truncate WAL so old plaintext pages don't linger on disk.
        let _ = conn.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);");
        drop(conn);
        self.set_encryption_key(new_key);
        Ok(count)
    }

    pub(crate) fn get_meta(&self, key: &str) -> Result<Option<String>, DbError> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT value FROM meta WHERE key = ?1",
            params![key],
            |row| row.get::<_, String>(0),
        )
        .optional()
        .map_err(|e| DbError::Backend(e.to_string()))
    }

    pub(crate) fn set_meta(&self, key: &str, value: &str) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO meta (key, value) VALUES (?1, ?2)",
            params![key, value],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn save_auth_key_blob(
        &self,
        dc_id: i32,
        blob: &[u8],
        now_unix: i64,
    ) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO auth_keys (dc_id, key_blob, updated_at) VALUES (?1, ?2, ?3)",
            params![dc_id, blob, now_unix],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn load_auth_key_blob(&self, dc_id: i32) -> Result<Option<Vec<u8>>, DbError> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT key_blob FROM auth_keys WHERE dc_id = ?1",
            params![dc_id],
            |row| row.get::<_, Vec<u8>>(0),
        )
        .optional()
        .map_err(|e| DbError::Backend(e.to_string()))
    }

    pub(crate) fn list_auth_key_blobs(&self) -> Result<Vec<(i32, Vec<u8>)>, DbError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT dc_id, key_blob FROM auth_keys ORDER BY dc_id ASC")
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, i32>(0)?, row.get::<_, Vec<u8>>(1)?))
            })
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row.map_err(|e| DbError::Backend(e.to_string()))?);
        }
        Ok(out)
    }

    pub(crate) fn delete_all_auth_keys(&self) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM auth_keys", [])
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn upsert_chat(&self, chat: &ChatRecord, now_unix: i64) -> Result<(), DbError> {
        let json = serde_json::to_string(&StoredChat::from(chat))
            .map_err(|e| DbError::Codec(e.to_string()))?;
        let key = self.key();
        let stored = seal_record_json(&key, &chat_aad(chat.id), &json)?;
        let (main_order, archive_order) = chat_list_orders(chat);
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO chats (chat_id, record_json, main_order, archive_order, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![chat.id, stored, main_order, archive_order, now_unix],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn load_chats(&self) -> Result<Vec<ChatRecord>, DbError> {
        let key = self.key();
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT chat_id, record_json FROM chats")
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            let (cid, raw) = row.map_err(|e| DbError::Backend(e.to_string()))?;
            let json = open_record_json(&key, &chat_aad(cid), &raw)?;
            let stored: StoredChat =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            out.push(stored.into());
        }
        Ok(out)
    }

    pub(crate) fn delete_chat(&self, chat_id: i64) -> Result<(), DbError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn
            .transaction()
            .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.execute("DELETE FROM chats WHERE chat_id = ?1", params![chat_id])
            .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.execute("DELETE FROM topics WHERE chat_id = ?1", params![chat_id])
            .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.execute("DELETE FROM messages WHERE chat_id = ?1", params![chat_id])
            .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.execute(
            "DELETE FROM message_expiry WHERE chat_id = ?1",
            params![chat_id],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.execute(
            "DELETE FROM history_gaps WHERE chat_id = ?1",
            params![chat_id],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.execute(
            "DELETE FROM send_queue WHERE chat_id = ?1",
            params![chat_id],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.commit().map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn wipe_all(&self) -> Result<(), DbError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn
            .transaction()
            .map_err(|e| DbError::Backend(e.to_string()))?;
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
            tx.execute(&format!("DELETE FROM {table}"), [])
                .map_err(|e| DbError::Backend(e.to_string()))?;
        }
        tx.execute("DELETE FROM meta WHERE key != 'schema_version'", [])
            .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.commit().map_err(|e| DbError::Backend(e.to_string()))?;
        let _ = conn.execute_batch("VACUUM; PRAGMA wal_checkpoint(TRUNCATE);");
        Ok(())
    }

    pub(crate) fn upsert_user(&self, user: &UserRecord, now_unix: i64) -> Result<(), DbError> {
        let json = serde_json::to_string(&StoredUser::from(user))
            .map_err(|e| DbError::Codec(e.to_string()))?;
        let key = self.key();
        let stored = seal_record_json(&key, &user_aad(user.id), &json)?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO users (user_id, record_json, updated_at) VALUES (?1, ?2, ?3)",
            params![user.id, stored, now_unix],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn load_users(&self) -> Result<Vec<UserRecord>, DbError> {
        let key = self.key();
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT user_id, record_json FROM users")
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let rows = stmt
            .query_map([], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            let (uid, raw) = row.map_err(|e| DbError::Backend(e.to_string()))?;
            let json = open_record_json(&key, &user_aad(uid), &raw)?;
            let stored: StoredUser =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            out.push(stored.into());
        }
        Ok(out)
    }

    pub(crate) fn upsert_topic(&self, topic: &TopicEntry) -> Result<(), DbError> {
        let json = serde_json::to_string(&StoredTopic::from(topic))
            .map_err(|e| DbError::Codec(e.to_string()))?;
        let key = self.key();
        let stored = seal_record_json(&key, &topic_aad(topic.chat_id, topic.topic_id), &json)?;
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO topics (chat_id, topic_id, record_json) VALUES (?1, ?2, ?3)",
            params![topic.chat_id, topic.topic_id, stored],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn load_topics(&self, chat_id: i64) -> Result<Vec<TopicEntry>, DbError> {
        let key = self.key();
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT topic_id, record_json FROM topics WHERE chat_id = ?1")
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let rows = stmt
            .query_map(params![chat_id], |row| {
                Ok((row.get::<_, i32>(0)?, row.get::<_, String>(1)?))
            })
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        for row in rows {
            let (tid, raw) = row.map_err(|e| DbError::Backend(e.to_string()))?;
            let json = open_record_json(&key, &topic_aad(chat_id, tid), &raw)?;
            let stored: StoredTopic =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            out.push(stored.into());
        }
        Ok(out)
    }

    pub(crate) fn upsert_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        messages: &[MessageEntry],
    ) -> Result<(), DbError> {
        if messages.is_empty() {
            return Ok(());
        }
        let key = self.key();
        let tid = topic_id.unwrap_or(0);
        let mut conn = self.conn.lock().unwrap();
        let tx = conn
            .transaction()
            .map_err(|e| DbError::Backend(e.to_string()))?;
        {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT OR REPLACE INTO messages (chat_id, topic_id, message_id, timestamp, record_json)
                     VALUES (?1, ?2, ?3, ?4, ?5)",
                )
                .map_err(|e| DbError::Backend(e.to_string()))?;
            for msg in messages {
                let json = serde_json::to_string(&StoredMessage::from(msg))
                    .map_err(|e| DbError::Codec(e.to_string()))?;
                let stored = seal_record_json(&key, &message_aad(chat_id, msg.id()), &json)?;
                stmt.execute(params![chat_id, tid, msg.id(), msg.timestamp(), stored])
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                if let Some(expires_at) = msg.expires_at() {
                    tx.execute(
                        "INSERT OR REPLACE INTO message_expiry (chat_id, message_id, expires_at)
                         VALUES (?1, ?2, ?3)",
                        params![chat_id, msg.id(), expires_at],
                    )
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                }
            }
        }
        tx.commit().map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn load_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        before_id: i64,
        limit: usize,
    ) -> Result<Vec<MessageEntry>, DbError> {
        let key = self.key();
        let limit_i64 = i64::try_from(limit).unwrap_or(i64::MAX);
        let conn = self.conn.lock().unwrap();
        let mut raw = Vec::new();
        match (topic_id, before_id > 0) {
            (Some(tid), true) => {
                let mut stmt = conn
                    .prepare(
                        "SELECT message_id, record_json FROM messages
                         WHERE chat_id = ?1 AND topic_id = ?2 AND message_id < ?3
                         ORDER BY message_id DESC LIMIT ?4",
                    )
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                let rows = stmt
                    .query_map(params![chat_id, tid, before_id, limit_i64], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                    })
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                for r in rows {
                    raw.push(r.map_err(|e| DbError::Backend(e.to_string()))?);
                }
            }
            (Some(tid), false) => {
                let mut stmt = conn
                    .prepare(
                        "SELECT message_id, record_json FROM messages
                         WHERE chat_id = ?1 AND topic_id = ?2
                         ORDER BY message_id DESC LIMIT ?3",
                    )
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                let rows = stmt
                    .query_map(params![chat_id, tid, limit_i64], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                    })
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                for r in rows {
                    raw.push(r.map_err(|e| DbError::Backend(e.to_string()))?);
                }
            }
            (None, true) => {
                let mut stmt = conn
                    .prepare(
                        "SELECT message_id, record_json FROM messages
                         WHERE chat_id = ?1 AND message_id < ?2
                         ORDER BY message_id DESC LIMIT ?3",
                    )
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                let rows = stmt
                    .query_map(params![chat_id, before_id, limit_i64], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                    })
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                for r in rows {
                    raw.push(r.map_err(|e| DbError::Backend(e.to_string()))?);
                }
            }
            (None, false) => {
                let mut stmt = conn
                    .prepare(
                        "SELECT message_id, record_json FROM messages
                         WHERE chat_id = ?1
                         ORDER BY message_id DESC LIMIT ?2",
                    )
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                let rows = stmt
                    .query_map(params![chat_id, limit_i64], |r| {
                        Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
                    })
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                for r in rows {
                    raw.push(r.map_err(|e| DbError::Backend(e.to_string()))?);
                }
            }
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

    pub(crate) fn load_messages_by_id(
        &self,
        chat_id: i64,
        message_ids: &[i64],
    ) -> Result<Vec<MessageEntry>, DbError> {
        let key = self.key();
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare_cached(
                "SELECT record_json FROM messages WHERE chat_id = ?1 AND message_id = ?2",
            )
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        for &id in message_ids {
            let blob = stmt
                .query_row(params![chat_id, id], |r| r.get::<_, String>(0))
                .optional()
                .map_err(|e| DbError::Backend(e.to_string()))?;
            if let Some(blob) = blob {
                let json = open_record_json(&key, &message_aad(chat_id, id), &blob)?;
                let stored: StoredMessage =
                    serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
                out.push(stored.into());
            }
        }
        Ok(out)
    }

    pub(crate) fn find_account_messages(
        &self,
        message_ids: &[i64],
    ) -> Result<Vec<(i64, i64)>, DbError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare_cached("SELECT chat_id FROM messages WHERE message_id = ?1 AND chat_id > ?2")
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        for &id in message_ids {
            let chats = stmt
                .query_map(params![id, MAX_CHANNEL_CHAT_ID], |r| r.get::<_, i64>(0))
                .map_err(|e| DbError::Backend(e.to_string()))?;
            for chat_id in chats {
                out.push((chat_id.map_err(|e| DbError::Backend(e.to_string()))?, id));
            }
        }
        Ok(out)
    }

    pub(crate) fn message_ids(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        range: RangeInclusive<i64>,
    ) -> Result<Vec<i64>, DbError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare_cached(
                "SELECT message_id FROM messages WHERE chat_id = ?1
                 AND message_id BETWEEN ?2 AND ?3 AND (?4 IS NULL OR topic_id = ?4)
                 ORDER BY message_id",
            )
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let rows = stmt
            .query_map(
                params![chat_id, range.start(), range.end(), topic_id],
                |r| r.get(0),
            )
            .map_err(|e| DbError::Backend(e.to_string()))?;
        rows.collect::<Result<_, _>>()
            .map_err(|e| DbError::Backend(e.to_string()))
    }

    pub(crate) fn expired_messages(&self, now: i64) -> Result<Vec<(i64, i64)>, DbError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare_cached("SELECT chat_id, message_id FROM message_expiry WHERE expires_at <= ?1")
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let rows = stmt
            .query_map(params![now], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|e| DbError::Backend(e.to_string()))?;
        rows.collect::<Result<_, _>>()
            .map_err(|e| DbError::Backend(e.to_string()))
    }

    pub(crate) fn delete_messages(&self, chat_id: i64, message_ids: &[i64]) -> Result<(), DbError> {
        if message_ids.is_empty() {
            return Ok(());
        }
        let mut conn = self.conn.lock().unwrap();
        let tx = conn
            .transaction()
            .map_err(|e| DbError::Backend(e.to_string()))?;
        {
            let mut stmt = tx
                .prepare_cached("DELETE FROM messages WHERE chat_id = ?1 AND message_id = ?2")
                .map_err(|e| DbError::Backend(e.to_string()))?;
            let mut expiry = tx
                .prepare_cached("DELETE FROM message_expiry WHERE chat_id = ?1 AND message_id = ?2")
                .map_err(|e| DbError::Backend(e.to_string()))?;
            for &mid in message_ids {
                stmt.execute(params![chat_id, mid])
                    .map_err(|e| DbError::Backend(e.to_string()))?;
                expiry
                    .execute(params![chat_id, mid])
                    .map_err(|e| DbError::Backend(e.to_string()))?;
            }
        }
        tx.commit().map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn clear_messages(&self) -> Result<(), DbError> {
        self.conn
            .lock()
            .unwrap()
            .execute_batch(CLEAR_MESSAGES)
            .map_err(|e| DbError::Backend(e.to_string()))
    }

    pub(crate) fn clear_chat_messages(&self, chat_id: i64) -> Result<(), DbError> {
        let mut conn = self.conn.lock().unwrap();
        let tx = conn
            .transaction()
            .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.execute("DELETE FROM messages WHERE chat_id = ?1", params![chat_id])
            .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.execute(
            "DELETE FROM message_expiry WHERE chat_id = ?1",
            params![chat_id],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.execute(
            "DELETE FROM history_gaps WHERE chat_id = ?1",
            params![chat_id],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        tx.commit().map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn search_messages(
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
        let conn = self.conn.lock().unwrap();
        let mut pairs = Vec::new();
        if let Some(cid) = chat_id {
            let mut stmt = conn
                .prepare(
                    "SELECT chat_id, message_id, record_json FROM messages WHERE chat_id = ?1 ORDER BY message_id DESC",
                )
                .map_err(|e| DbError::Backend(e.to_string()))?;
            let rows = stmt
                .query_map(params![cid], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .map_err(|e| DbError::Backend(e.to_string()))?;
            for row in rows {
                let (c, mid, blob) = row.map_err(|e| DbError::Backend(e.to_string()))?;
                let json = open_record_json(&key, &message_aad(c, mid), &blob)?;
                let stored: StoredMessage =
                    serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
                let entry: MessageEntry = stored.into();
                if entry
                    .message_content_to_string()
                    .to_lowercase()
                    .contains(&needle)
                {
                    pairs.push((c, entry));
                    if pairs.len() >= limit {
                        break;
                    }
                }
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT chat_id, message_id, record_json FROM messages ORDER BY timestamp DESC, message_id DESC",
                )
                .map_err(|e| DbError::Backend(e.to_string()))?;
            let rows = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, i64>(0)?,
                        r.get::<_, i64>(1)?,
                        r.get::<_, String>(2)?,
                    ))
                })
                .map_err(|e| DbError::Backend(e.to_string()))?;
            for row in rows {
                let (c, mid, blob) = row.map_err(|e| DbError::Backend(e.to_string()))?;
                let json = open_record_json(&key, &message_aad(c, mid), &blob)?;
                let stored: StoredMessage =
                    serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
                let entry: MessageEntry = stored.into();
                if entry
                    .message_content_to_string()
                    .to_lowercase()
                    .contains(&needle)
                {
                    pairs.push((c, entry));
                    if pairs.len() >= limit {
                        break;
                    }
                }
            }
        }
        Ok(pairs)
    }

    pub(crate) fn record_history_gap(&self, gap: HistoryGap) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR IGNORE INTO history_gaps (chat_id, topic_id, min_id, max_id) VALUES (?1, ?2, ?3, ?4)",
            params![gap.chat_id, gap.topic_id, gap.min_id, gap.max_id],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn load_history_gaps(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
    ) -> Result<Vec<HistoryGap>, DbError> {
        let conn = self.conn.lock().unwrap();
        let mut out = Vec::new();
        if let Some(tid) = topic_id {
            let mut stmt = conn
                .prepare(
                    "SELECT chat_id, topic_id, min_id, max_id FROM history_gaps
                     WHERE chat_id = ?1 AND topic_id = ?2 ORDER BY min_id ASC",
                )
                .map_err(|e| DbError::Backend(e.to_string()))?;
            let rows = stmt
                .query_map(params![chat_id, tid], |r| {
                    Ok(HistoryGap {
                        chat_id: r.get(0)?,
                        topic_id: r.get(1)?,
                        min_id: r.get(2)?,
                        max_id: r.get(3)?,
                    })
                })
                .map_err(|e| DbError::Backend(e.to_string()))?;
            for r in rows {
                out.push(r.map_err(|e| DbError::Backend(e.to_string()))?);
            }
        } else {
            let mut stmt = conn
                .prepare(
                    "SELECT chat_id, topic_id, min_id, max_id FROM history_gaps
                     WHERE chat_id = ?1 ORDER BY min_id ASC",
                )
                .map_err(|e| DbError::Backend(e.to_string()))?;
            let rows = stmt
                .query_map(params![chat_id], |r| {
                    Ok(HistoryGap {
                        chat_id: r.get(0)?,
                        topic_id: r.get(1)?,
                        min_id: r.get(2)?,
                        max_id: r.get(3)?,
                    })
                })
                .map_err(|e| DbError::Backend(e.to_string()))?;
            for r in rows {
                out.push(r.map_err(|e| DbError::Backend(e.to_string()))?);
            }
        }
        Ok(out)
    }

    pub(crate) fn resolve_history_gap(&self, gap: HistoryGap) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM history_gaps WHERE chat_id = ?1 AND topic_id = ?2 AND min_id = ?3 AND max_id = ?4",
            params![gap.chat_id, gap.topic_id, gap.min_id, gap.max_id],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn enqueue_send(&self, send: &QueuedSend) -> Result<(), DbError> {
        let key = self.key();
        let payload = serde_json::to_string(send).map_err(|e| DbError::Codec(e.to_string()))?;
        let stored = seal_record_json(&key, &send_queue_aad(send.local_id), &payload)?;
        let err_col = if key.is_empty() {
            send.error.as_str()
        } else {
            ""
        };
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO send_queue
             (local_id, chat_id, topic_id, payload_json, state, error_text, created_at, attempts)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            params![
                send.local_id,
                send.chat_id,
                send.topic_id.unwrap_or(0),
                stored,
                send.state.as_str(),
                err_col,
                send.created_at,
                i64::from(send.attempts),
            ],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn update_send_state(
        &self,
        local_id: i64,
        state: SendQueueState,
        error: &str,
        attempts: u32,
    ) -> Result<(), DbError> {
        let key = self.key();
        let conn = self.conn.lock().unwrap();
        let existing: Option<String> = conn
            .query_row(
                "SELECT payload_json FROM send_queue WHERE local_id = ?1",
                params![local_id],
                |r| r.get(0),
            )
            .optional()
            .map_err(|e| DbError::Backend(e.to_string()))?;
        if let Some(blob) = existing {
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
            conn.execute(
                "UPDATE send_queue SET payload_json = ?1, state = ?2, error_text = ?3, attempts = ?4
                 WHERE local_id = ?5",
                params![stored, state.as_str(), err_col, i64::from(attempts), local_id],
            )
            .map_err(|e| DbError::Backend(e.to_string()))?;
        }
        Ok(())
    }

    pub(crate) fn remove_send(&self, local_id: i64) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "DELETE FROM send_queue WHERE local_id = ?1",
            params![local_id],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn load_send_queue(&self) -> Result<Vec<QueuedSend>, DbError> {
        let key = self.key();
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare("SELECT local_id, payload_json FROM send_queue ORDER BY local_id ASC")
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?)))
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            let (lid, blob) = r.map_err(|e| DbError::Backend(e.to_string()))?;
            let json = open_record_json(&key, &send_queue_aad(lid), &blob)?;
            let item: QueuedSend =
                serde_json::from_str(&json).map_err(|e| DbError::Codec(e.to_string()))?;
            out.push(item);
        }
        Ok(out)
    }

    pub(crate) fn upsert_file(&self, file: &CachedFileRecord) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute(
            "INSERT OR REPLACE INTO files
             (file_id, chat_id, local_path, size, downloaded_size, completed, last_accessed)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                file.file_id,
                file.chat_id,
                file.local_path,
                file.size,
                file.downloaded_size,
                i32::from(file.completed),
                file.last_accessed,
            ],
        )
        .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn load_file(&self, file_id: i32) -> Result<Option<CachedFileRecord>, DbError> {
        let conn = self.conn.lock().unwrap();
        conn.query_row(
            "SELECT file_id, chat_id, local_path, size, downloaded_size, completed, last_accessed
             FROM files WHERE file_id = ?1",
            params![file_id],
            row_to_cached_file,
        )
        .optional()
        .map_err(|e| DbError::Backend(e.to_string()))
    }

    pub(crate) fn load_all_files(&self) -> Result<Vec<CachedFileRecord>, DbError> {
        let conn = self.conn.lock().unwrap();
        let mut stmt = conn
            .prepare(
                "SELECT file_id, chat_id, local_path, size, downloaded_size, completed, last_accessed
                 FROM files ORDER BY last_accessed DESC",
            )
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let rows = stmt
            .query_map([], row_to_cached_file)
            .map_err(|e| DbError::Backend(e.to_string()))?;
        let mut out = Vec::new();
        for r in rows {
            out.push(r.map_err(|e| DbError::Backend(e.to_string()))?);
        }
        Ok(out)
    }

    pub(crate) fn delete_file(&self, file_id: i32) -> Result<(), DbError> {
        let conn = self.conn.lock().unwrap();
        conn.execute("DELETE FROM files WHERE file_id = ?1", params![file_id])
            .map_err(|e| DbError::Backend(e.to_string()))?;
        Ok(())
    }

    pub(crate) fn clear_files_for_chat(
        &self,
        chat_id: Option<i64>,
    ) -> Result<Vec<CachedFileRecord>, DbError> {
        let all = self.load_all_files()?;
        let removed: Vec<CachedFileRecord> = all
            .into_iter()
            .filter(|f| chat_id.is_none_or(|cid| f.chat_id == cid))
            .collect();
        let conn = self.conn.lock().unwrap();
        if let Some(cid) = chat_id {
            conn.execute("DELETE FROM files WHERE chat_id = ?1", params![cid])
                .map_err(|e| DbError::Backend(e.to_string()))?;
        } else {
            conn.execute("DELETE FROM files", [])
                .map_err(|e| DbError::Backend(e.to_string()))?;
        }
        Ok(removed)
    }
}

fn row_to_cached_file(row: &rusqlite::Row<'_>) -> rusqlite::Result<CachedFileRecord> {
    Ok(CachedFileRecord {
        file_id: row.get(0)?,
        chat_id: row.get(1)?,
        local_path: row.get(2)?,
        size: row.get(3)?,
        downloaded_size: row.get(4)?,
        completed: row.get::<_, i32>(5)? != 0,
        last_accessed: row.get(6)?,
    })
}
