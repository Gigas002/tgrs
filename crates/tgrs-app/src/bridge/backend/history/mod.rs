//! Loading the open chat: its history, topics and pinned messages, searches and jumps.

use std::sync::atomic::Ordering;
use tgrs_i18n::t;

use tgrs_core::model::GlobalSearchHit;

use super::Backend;
use crate::bridge::types::{BackendCommand, BackendEvent};

/// Messages per history request.
const BATCH: i32 = 50;

/// Which way more history is loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Direction {
    /// Before the oldest loaded message.
    Older,
    /// After the newest loaded message.
    Newer,
}

impl Backend {
    /// Opens `chat_id`: the store points at it at once, then its history, pins and (in a
    /// forum) topics are loaded and it is marked read.
    pub(super) fn open_chat(&self, chat_id: i64) {
        self.store.open_chat(chat_id);
        self.changed(true, true);
        if self.store.is_forum(chat_id) {
            self.run(BackendCommand::LoadTopics);
        }
        #[cfg(feature = "sponsored-messages")]
        if self
            .store
            .chat_state(chat_id)
            .is_some_and(|c| c.kind == tgrs_core::model::ChatKind::Channel)
        {
            self.run(BackendCommand::LoadSponsoredMessages(chat_id));
        }
        self.load_open_chat();
    }

    pub(super) fn select_topic(&self, topic_id: Option<i32>) {
        self.store.show_topic(topic_id);
        self.changed(true, true);
        if self.store.open_chat_id_i64() != 0 {
            self.load_open_chat();
        }
    }

    fn load_open_chat(&self) {
        self.load_more(Direction::Older);
        self.run(BackendCommand::LoadPinnedMessages);
        self.view_messages();
    }

    /// Loads more history, unless some is loading already.
    pub(super) fn load_more(&self, direction: Direction) {
        let store = &self.store;
        if store.open_chat_id_i64() == 0 || store.is_history_loading() {
            return;
        }
        if direction == Direction::Newer && store.open_chat_messages().is_empty() {
            return;
        }
        // Set now: a request that follows waits for this one
        store.set_history_loading(true);
        let this = self.clone();
        let (chat_id, topic_id) = (store.open_chat_id_i64(), store.open_topic_id());
        self.load.run(async move {
            // Left before its turn came
            if this.is_open(chat_id, topic_id) {
                match direction {
                    Direction::Older => this.load_older(chat_id, topic_id).await,
                    Direction::Newer => this.load_newer(chat_id, topic_id).await,
                }
            }
            this.loaded(chat_id, topic_id);
        });
    }

    /// Ends a history load; the flag of a chat opened meanwhile is left to its own load.
    fn loaded(&self, chat_id: i64, topic_id: Option<i32>) {
        if self.is_open(chat_id, topic_id) {
            self.store.set_history_loading(false);
            self.changed(false, true);
        }
    }

    async fn load_older(&self, chat_id: i64, topic_id: Option<i32>) {
        let store = &self.store;
        // An empty chat gets two batches to fill the window, scrolling one
        let target = if store.open_chat_messages().is_empty() {
            2 * BATCH as usize
        } else {
            BATCH as usize
        };
        let mut count = 0;
        while count < target {
            // Always from the oldest message loaded, for continuity
            let from = store.oldest_message_id().unwrap_or(0);
            let (entries, _) = self
                .requests
                .get_chat_history_batch(chat_id, topic_id, from, 0, BATCH)
                .await;
            if entries.is_empty() || !self.is_open(chat_id, topic_id) {
                break;
            }
            count += entries.len();
            store.open_chat_messages().insert_messages(entries);
            // Nothing older came: the start of the chat
            if store.oldest_message_id().unwrap_or(0) == from {
                break;
            }
            // Show the first batch while the next one loads
            self.changed(false, true);
        }
    }

    async fn load_newer(&self, chat_id: i64, topic_id: Option<i32>) {
        let Some(from) = self.store.open_chat_messages().newest_message_id() else {
            return;
        };
        // TDLib: offset -N is `from` and N newer messages, and needs limit >= N
        let (entries, _) = self
            .requests
            .get_chat_history_batch(chat_id, topic_id, from, -(BATCH - 1), BATCH)
            .await;
        if self.is_open(chat_id, topic_id) {
            let newer = entries.into_iter().filter(|entry| entry.id() != from);
            self.store.open_chat_messages().insert_messages(newer);
        }
    }

    /// Shows `message_id` in the open chat, loading the history around it when needed.
    pub(super) async fn jump_to(&self, message_id: i64) {
        // A window around the target. TDLib's offset must be > -100, so the newer
        // messages come in several batches.
        const OLDER: i32 = 100;
        const NEWER: i32 = 99;
        const NEWER_BATCHES: usize = 3;

        let store = &self.store;
        let (chat_id, topic_id) = (store.open_chat_id_i64(), store.open_topic_id());
        if chat_id == 0 {
            return;
        }
        if store.open_chat_messages().get_message(message_id).is_none() {
            store.clear_open_chat_messages();
            store.set_history_loading(true);
            let (mut entries, _) = self
                .requests
                .get_chat_history_batch(chat_id, topic_id, message_id, 0, OLDER)
                .await;
            let mut from = message_id;
            for _ in 0..NEWER_BATCHES {
                let (batch, _) = self
                    .requests
                    .get_chat_history_batch(chat_id, topic_id, from, -(NEWER - 1), NEWER)
                    .await;
                // The message at the edge is loaded already
                let newer: Vec<_> = batch.into_iter().filter(|e| e.id() != from).collect();
                let Some(newest) = newer.iter().map(|e| e.id()).max() else {
                    break;
                };
                from = newest;
                entries.extend(newer);
            }
            if !self.is_open(chat_id, topic_id) {
                return;
            }
            if entries.is_empty() {
                tracing::warn!(message_id, "no messages around the jump's target");
            }
            store.open_chat_messages().insert_messages(entries);
            store.set_history_loading(false);
            self.changed(false, true);
        }
        self.emit(BackendEvent::JumpToMessage {
            chat_id,
            message_id,
        });
    }

    pub(super) async fn next_mention(&self, chat_id: i64) {
        let topic = (self.store.open_chat_id_i64() == chat_id)
            .then(|| self.store.open_message_topic())
            .flatten();
        match self.requests.next_unread_mention(chat_id, topic).await {
            Ok(Some(message)) if self.store.open_chat_id_i64() == chat_id => {
                self.jump_to(message.id()).await;
            }
            Ok(Some(message)) => self.emit(BackendEvent::JumpToMessage {
                chat_id,
                message_id: message.id(),
            }),
            Ok(None) => self.status(t!("history-no-unread-mentions")),
            Err(e) => self.error(t!("history-cant-find-mentions", error = e.message)),
        }
    }

    pub(super) async fn next_reaction(&self, chat_id: i64) {
        let topic = (self.store.open_chat_id_i64() == chat_id)
            .then(|| self.store.open_message_topic())
            .flatten();
        match self.requests.next_unread_reaction(chat_id, topic).await {
            Ok(Some(message)) if self.store.open_chat_id_i64() == chat_id => {
                self.jump_to(message.id()).await;
            }
            Ok(Some(message)) => self.emit(BackendEvent::JumpToMessage {
                chat_id,
                message_id: message.id(),
            }),
            Ok(None) => self.status(t!("history-no-unread-reactions")),
            Err(e) => self.error(t!("history-cant-find-reactions", error = e.message)),
        }
    }

    pub(super) async fn load_pins(&self) {
        let store = &self.store;
        let (chat_id, topic_id) = (store.open_chat_id_i64(), store.open_topic_id());
        if chat_id == 0 {
            return;
        }
        let topic = store.open_message_topic();
        let pins = self
            .requests
            .fetch_all_pinned_messages(chat_id, topic)
            .await;
        if self.is_open(chat_id, topic_id) {
            store.set_open_chat_pinned(pins.clone());
            self.emit(BackendEvent::PinnedLoaded(pins));
            self.changed(false, true);
        }
    }

    pub(super) async fn load_sponsored(&self, chat_id: i64) {
        #[cfg(feature = "sponsored-messages")]
        {
            match self.requests.get_chat_sponsored_messages(chat_id).await {
                Ok(messages) if self.store.open_chat_id_i64() == chat_id => {
                    self.store.set_open_chat_sponsored(messages);
                    self.changed(false, true);
                }
                Ok(_) => {}
                Err(e) => {
                    tracing::debug!(chat_id, error = %e.message, "no sponsored messages");
                }
            }
        }
        #[cfg(not(feature = "sponsored-messages"))]
        {
            let _ = chat_id;
        }
    }

    pub(super) async fn view_sponsored(&self, chat_id: i64, message_id: i64) {
        #[cfg(feature = "sponsored-messages")]
        {
            self.requests
                .view_sponsored_message(chat_id, message_id)
                .await;
        }
        #[cfg(not(feature = "sponsored-messages"))]
        {
            let _ = (chat_id, message_id);
        }
    }

    pub(super) async fn click_sponsored(&self, chat_id: i64, message_id: i64, url: String) {
        #[cfg(feature = "sponsored-messages")]
        {
            if let Err(e) = self
                .requests
                .click_sponsored_message(chat_id, message_id, false)
                .await
            {
                tracing::debug!(
                    chat_id,
                    message_id,
                    error = %e.message,
                    "failed to record sponsored message click"
                );
            }
            if !url.trim().is_empty() {
                self.run(BackendCommand::OpenUrl(url));
            }
        }
        #[cfg(not(feature = "sponsored-messages"))]
        {
            let _ = (chat_id, message_id, url);
        }
    }

    pub(super) async fn load_topics(&self) {
        let chat_id = self.store.open_chat_id_i64();
        match self.requests.get_forum_topics(chat_id).await {
            Ok(topics) if self.store.open_chat_id_i64() == chat_id => {
                self.store.set_open_chat_topics(topics);
                self.changed(true, true);
            }
            Ok(_) => {}
            Err(e) => self.error(t!("history-no-topics", error = e.message)),
        }
    }

    pub(super) async fn search(&self, query: String, filter: tgrs_core::model::ChatSearchFilter) {
        let chat_id = self.store.open_chat_id_i64();
        if chat_id == 0 {
            self.status(t!("history-search-no-chat"));
            return;
        }
        let topic = self.store.open_message_topic();
        let found = match self
            .requests
            .search_chat_messages(chat_id, topic, query, filter, BATCH)
            .await
        {
            Ok(found) => {
                self.status(t!("history-search-results", count = found.len()));
                found
            }
            Err(e) => {
                self.error(t!("history-search-failed", error = e.message));
                Vec::new()
            }
        };
        self.emit(BackendEvent::SearchResults(found));
    }

    pub(super) async fn search_all(&self, query: String) {
        let query = query.trim().to_owned();
        let found = if query.is_empty() {
            Ok(Vec::new())
        } else {
            self.requests.search_global_messages(query, BATCH).await
        };
        let hits = match found {
            Ok(found) => found
                .into_iter()
                .map(|(chat_id, message)| GlobalSearchHit {
                    chat_id,
                    chat_title: self
                        .store
                        .chat_state(chat_id)
                        .map_or_else(|| t!("history-chat", id = chat_id), |chat| chat.title),
                    message,
                })
                .collect(),
            Err(e) => {
                self.error(t!("history-search-failed", error = e.message));
                Vec::new()
            }
        };
        self.emit(BackendEvent::GlobalSearchResults(hits));
    }

    /// Marks the open chat's messages read, once for however many arrive meanwhile.
    pub(super) fn view_messages(&self) {
        if self.view_pending.swap(true, Ordering::AcqRel) {
            return;
        }
        let this = self.clone();
        // After the load that brings them, and in order with what we send
        self.load.run(async move {
            let queue = this.send.clone();
            queue.run(async move {
                // Reads what's unread when it's sent
                this.view_pending.store(false, Ordering::Release);
                this.requests.view_all_messages().await;
            });
        });
    }
}
