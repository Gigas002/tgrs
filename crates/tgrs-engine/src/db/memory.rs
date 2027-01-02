//! In-memory storage backend for tests and ephemeral sessions.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::RangeInclusive;
use std::sync::{Arc, Mutex};

use tgrs_core::model::{ChatRecord, MessageEntry, TopicEntry, UserRecord};

use super::{
    CachedFileRecord, DbError, HistoryGap, MAX_CHANNEL_CHAT_ID, QueuedSend, SendQueueState,
};

#[derive(Debug, Default)]
struct Inner {
    meta: HashMap<String, String>,
    auth_keys: BTreeMap<i32, Vec<u8>>,
    chats: HashMap<i64, ChatRecord>,
    users: HashMap<i64, UserRecord>,
    topics: HashMap<(i64, i32), TopicEntry>,
    /// Keyed by `(chat_id, message_id)` storing `(topic_id, MessageEntry)`.
    messages: BTreeMap<(i64, i64), (i32, MessageEntry)>,
    gaps: BTreeSet<HistoryGap>,
    send_queue: BTreeMap<i64, QueuedSend>,
    files: HashMap<i32, CachedFileRecord>,
}

/// Ephemeral in-memory implementation of the `tgrs-engine` database.
#[derive(Debug, Clone, Default)]
pub struct MemoryStorage {
    inner: Arc<Mutex<Inner>>,
}

impl MemoryStorage {
    pub(crate) fn get_meta(&self, key: &str) -> Result<Option<String>, DbError> {
        Ok(self.inner.lock().unwrap().meta.get(key).cloned())
    }

    pub(crate) fn set_meta(&self, key: &str, value: &str) -> Result<(), DbError> {
        self.inner
            .lock()
            .unwrap()
            .meta
            .insert(key.to_owned(), value.to_owned());
        Ok(())
    }

    pub(crate) fn save_auth_key_blob(&self, dc_id: i32, blob: &[u8]) -> Result<(), DbError> {
        self.inner
            .lock()
            .unwrap()
            .auth_keys
            .insert(dc_id, blob.to_vec());
        Ok(())
    }

    pub(crate) fn load_auth_key_blob(&self, dc_id: i32) -> Result<Option<Vec<u8>>, DbError> {
        Ok(self.inner.lock().unwrap().auth_keys.get(&dc_id).cloned())
    }

    pub(crate) fn list_auth_key_blobs(&self) -> Result<Vec<(i32, Vec<u8>)>, DbError> {
        Ok(self
            .inner
            .lock()
            .unwrap()
            .auth_keys
            .iter()
            .map(|(dc, blob)| (*dc, blob.clone()))
            .collect())
    }

    pub(crate) fn delete_all_auth_keys(&self) -> Result<(), DbError> {
        self.inner.lock().unwrap().auth_keys.clear();
        Ok(())
    }

    pub(crate) fn upsert_chat(&self, chat: &ChatRecord) -> Result<(), DbError> {
        self.inner
            .lock()
            .unwrap()
            .chats
            .insert(chat.id, chat.clone());
        Ok(())
    }

    pub(crate) fn load_chats(&self) -> Result<Vec<ChatRecord>, DbError> {
        Ok(self.inner.lock().unwrap().chats.values().cloned().collect())
    }

    pub(crate) fn delete_chat(&self, chat_id: i64) -> Result<(), DbError> {
        let mut inner = self.inner.lock().unwrap();
        inner.chats.remove(&chat_id);
        inner.topics.retain(|&(cid, _), _| cid != chat_id);
        inner.messages.retain(|&(cid, _), _| cid != chat_id);
        inner.gaps.retain(|g| g.chat_id != chat_id);
        inner.send_queue.retain(|_, q| q.chat_id != chat_id);
        Ok(())
    }

    pub(crate) fn wipe_all(&self) -> Result<(), DbError> {
        let mut inner = self.inner.lock().unwrap();
        inner.auth_keys.clear();
        inner.chats.clear();
        inner.users.clear();
        inner.topics.clear();
        inner.messages.clear();
        inner.gaps.clear();
        inner.send_queue.clear();
        inner.files.clear();
        inner.meta.clear();
        Ok(())
    }

    pub(crate) fn upsert_user(&self, user: &UserRecord) -> Result<(), DbError> {
        self.inner
            .lock()
            .unwrap()
            .users
            .insert(user.id, user.clone());
        Ok(())
    }

    pub(crate) fn load_users(&self) -> Result<Vec<UserRecord>, DbError> {
        Ok(self.inner.lock().unwrap().users.values().cloned().collect())
    }

    pub(crate) fn upsert_topic(&self, topic: &TopicEntry) -> Result<(), DbError> {
        self.inner
            .lock()
            .unwrap()
            .topics
            .insert((topic.chat_id, topic.topic_id), topic.clone());
        Ok(())
    }

    pub(crate) fn load_topics(&self, chat_id: i64) -> Result<Vec<TopicEntry>, DbError> {
        Ok(self
            .inner
            .lock()
            .unwrap()
            .topics
            .iter()
            .filter(|((cid, _), _)| *cid == chat_id)
            .map(|(_, t)| t.clone())
            .collect())
    }

    pub(crate) fn upsert_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        messages: &[MessageEntry],
    ) -> Result<(), DbError> {
        let mut inner = self.inner.lock().unwrap();
        for msg in messages {
            let key = (chat_id, msg.id());
            let known = inner.messages.get(&key).map(|(topic, _)| *topic);
            let topic = topic_id.or(known).unwrap_or(0);
            inner.messages.insert(key, (topic, msg.clone()));
        }
        Ok(())
    }

    pub(crate) fn load_messages(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        before_id: i64,
        limit: usize,
    ) -> Result<Vec<MessageEntry>, DbError> {
        let inner = self.inner.lock().unwrap();
        let mut matched: Vec<MessageEntry> = inner
            .messages
            .range((chat_id, i64::MIN)..=(chat_id, i64::MAX))
            .rev()
            .filter(|((_, mid), (tid, _))| {
                (before_id <= 0 || *mid < before_id) && topic_id.is_none_or(|want| *tid == want)
            })
            .take(limit)
            .map(|(_, (_, msg))| msg.clone())
            .collect();
        matched.reverse();
        Ok(matched)
    }

    pub(crate) fn load_messages_by_id(
        &self,
        chat_id: i64,
        message_ids: &[i64],
    ) -> Result<Vec<MessageEntry>, DbError> {
        let inner = self.inner.lock().unwrap();
        Ok(message_ids
            .iter()
            .filter_map(|&id| inner.messages.get(&(chat_id, id)))
            .map(|(_, message)| message.clone())
            .collect())
    }

    pub(crate) fn find_account_messages(
        &self,
        message_ids: &[i64],
    ) -> Result<Vec<(i64, i64)>, DbError> {
        let inner = self.inner.lock().unwrap();
        Ok(inner
            .messages
            .range((MAX_CHANNEL_CHAT_ID + 1, i64::MIN)..)
            .map(|(&key, _)| key)
            .filter(|(_, id)| message_ids.contains(id))
            .collect())
    }

    pub(crate) fn message_ids(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
        range: RangeInclusive<i64>,
    ) -> Result<Vec<i64>, DbError> {
        let inner = self.inner.lock().unwrap();
        // Not a range of the map: that panics when it ends before it starts
        Ok(inner
            .messages
            .range((chat_id, i64::MIN)..=(chat_id, i64::MAX))
            .filter(|((_, id), (topic, _))| {
                range.contains(id) && topic_id.is_none_or(|want| *topic == want)
            })
            .map(|(&(_, id), _)| id)
            .collect())
    }

    pub(crate) fn expired_messages(&self, now: i64) -> Result<Vec<(i64, i64)>, DbError> {
        let inner = self.inner.lock().unwrap();
        Ok(inner
            .messages
            .iter()
            .filter(|(_, (_, m))| m.expires_at().is_some_and(|at| i64::from(at) <= now))
            .map(|(&key, _)| key)
            .collect())
    }

    pub(crate) fn delete_messages(&self, chat_id: i64, message_ids: &[i64]) -> Result<(), DbError> {
        let mut inner = self.inner.lock().unwrap();
        for &mid in message_ids {
            inner.messages.remove(&(chat_id, mid));
        }
        Ok(())
    }

    pub(crate) fn clear_messages(&self) -> Result<(), DbError> {
        let mut inner = self.inner.lock().unwrap();
        inner.messages.clear();
        inner.gaps.clear();
        Ok(())
    }

    pub(crate) fn clear_chat_messages(&self, chat_id: i64) -> Result<(), DbError> {
        let mut inner = self.inner.lock().unwrap();
        inner.messages.retain(|&(cid, _), _| cid != chat_id);
        inner.gaps.retain(|g| g.chat_id != chat_id);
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
        let needle = query.to_lowercase();
        let inner = self.inner.lock().unwrap();
        let mut out = Vec::new();
        for (&(cid, _), (_, msg)) in inner.messages.iter().rev() {
            if let Some(target) = chat_id
                && cid != target
            {
                continue;
            }
            if msg
                .message_content_to_string()
                .to_lowercase()
                .contains(&needle)
            {
                out.push((cid, msg.clone()));
                if out.len() >= limit {
                    break;
                }
            }
        }
        Ok(out)
    }

    pub(crate) fn record_history_gap(&self, gap: HistoryGap) -> Result<(), DbError> {
        self.inner.lock().unwrap().gaps.insert(gap);
        Ok(())
    }

    pub(crate) fn load_history_gaps(
        &self,
        chat_id: i64,
        topic_id: Option<i32>,
    ) -> Result<Vec<HistoryGap>, DbError> {
        let tid = topic_id.unwrap_or(0);
        Ok(self
            .inner
            .lock()
            .unwrap()
            .gaps
            .iter()
            .filter(|g| g.chat_id == chat_id && (topic_id.is_none() || g.topic_id == tid))
            .copied()
            .collect())
    }

    pub(crate) fn resolve_history_gap(&self, gap: HistoryGap) -> Result<(), DbError> {
        self.inner.lock().unwrap().gaps.remove(&gap);
        Ok(())
    }

    pub(crate) fn enqueue_send(&self, send: &QueuedSend) -> Result<(), DbError> {
        self.inner
            .lock()
            .unwrap()
            .send_queue
            .insert(send.local_id, send.clone());
        Ok(())
    }

    pub(crate) fn update_send_state(
        &self,
        local_id: i64,
        state: SendQueueState,
        error: &str,
        attempts: u32,
    ) -> Result<(), DbError> {
        if let Some(entry) = self.inner.lock().unwrap().send_queue.get_mut(&local_id) {
            entry.state = state;
            entry.error = error.to_owned();
            entry.attempts = attempts;
        }
        Ok(())
    }

    pub(crate) fn remove_send(&self, local_id: i64) -> Result<(), DbError> {
        self.inner.lock().unwrap().send_queue.remove(&local_id);
        Ok(())
    }

    pub(crate) fn load_send_queue(&self) -> Result<Vec<QueuedSend>, DbError> {
        Ok(self
            .inner
            .lock()
            .unwrap()
            .send_queue
            .values()
            .cloned()
            .collect())
    }

    pub(crate) fn upsert_file(&self, file: &CachedFileRecord) -> Result<(), DbError> {
        self.inner
            .lock()
            .unwrap()
            .files
            .insert(file.file_id, file.clone());
        Ok(())
    }

    pub(crate) fn load_file(&self, file_id: i32) -> Result<Option<CachedFileRecord>, DbError> {
        Ok(self.inner.lock().unwrap().files.get(&file_id).cloned())
    }

    pub(crate) fn load_all_files(&self) -> Result<Vec<CachedFileRecord>, DbError> {
        Ok(self.inner.lock().unwrap().files.values().cloned().collect())
    }

    pub(crate) fn delete_file(&self, file_id: i32) -> Result<(), DbError> {
        self.inner.lock().unwrap().files.remove(&file_id);
        Ok(())
    }

    pub(crate) fn clear_files_for_chat(
        &self,
        chat_id: Option<i64>,
    ) -> Result<Vec<CachedFileRecord>, DbError> {
        let mut inner = self.inner.lock().unwrap();
        let mut removed = Vec::new();
        inner.files.retain(|_, record| {
            let matches = chat_id.is_none_or(|cid| record.chat_id == cid);
            if matches {
                removed.push(record.clone());
                false
            } else {
                true
            }
        });
        Ok(removed)
    }
}
