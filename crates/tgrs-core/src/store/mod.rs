//! Backend-neutral in-memory Telegram state: chats, users, groups, topics,
//! transfers, activities, and the open chat session.
//!
//! Backend update loops (TDLib, `tgrs-engine`, or the offline demo) write here;
//! `tgrs-app` and the frontends read through the accessors.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use tgrs_i18n::t;

use crate::model::{
    ActivityKind, BasicGroupFullRecord, BasicGroupRecord, ChatActivity, ChatKind, ChatListEntry,
    ChatPeerKind, ChatPosition, ChatRecord, ChatState, FileProgress, ForwardOrigin, Media,
    MediaFile, MemberPreview, MessageAlert, MessageEntry, MessageTopicRef, OrderedChat, Profile,
    ProfileEdit, ProfileSource, SponsoredMessage, SupergroupFullRecord, SupergroupRecord,
    TdChatList, TdMessageSender, TopicEntry, TopicInfoUpdate, TopicStateUpdate, Transfer,
    TransferPurpose, TransferState, UserFullRecord, UserKind, UserRecord, UserStatusKind,
    ids::{AtomicChatId, ChatId},
    profile::member_count_text,
};
pub use crate::open_chat::OpenChatMessageStore;

#[cfg(test)]
mod tests;

/// The name of the row standing for the archive in the main chat list.
pub fn archive_name() -> &'static str {
    t!("store-archived-chats")
}

/// Archived chats named in the archive row's preview at most.
const ARCHIVE_PREVIEW_CHATS: usize = 10;

/// Backend-neutral in-memory Telegram state shared with the UI.
#[derive(Debug)]
pub struct Store {
    /// The IDs of the files that are on disk, for messages that were read before they were.
    files: Mutex<HashSet<i32>>,
    /// Downloads the user started, by file ID.
    transfers: Mutex<HashMap<i32, Transfer>>,
    /// Counts started downloads, to list newer first.
    transfers_started: AtomicU64,
    /// What others are doing in each chat, latest first.
    activities: Mutex<HashMap<i64, Vec<ChatActivity>>>,
    users: Mutex<HashMap<i64, UserRecord>>,
    basic_groups: Mutex<HashMap<i64, BasicGroupRecord>>,
    supergroups: Mutex<HashMap<i64, SupergroupRecord>>,
    chats: Mutex<HashMap<i64, ChatRecord>>,

    // Ordered chat list indices
    chats_index: Mutex<BTreeSet<OrderedChat>>,
    /// Chats of the Archive chat list, ordered like `chats_index`.
    archive_index: Mutex<BTreeSet<OrderedChat>>,

    users_full_info: Mutex<HashMap<i64, UserFullRecord>>,
    basic_groups_full_info: Mutex<HashMap<i64, BasicGroupFullRecord>>,
    supergroups_full_info: Mutex<HashMap<i64, SupergroupFullRecord>>,

    me: AtomicI64,
    open_chat_id: AtomicChatId,
    /// Message cache and view window for the open chat.
    open_chat_messages: Mutex<OpenChatMessageStore>,
    /// Pinned messages for the open chat (newest pin first).
    open_chat_pinned: Mutex<Vec<MessageEntry>>,
    /// Sponsored messages for the open channel (cleared on chat switch).
    open_chat_sponsored: Mutex<Vec<SponsoredMessage>>,
    open_chat_user: Mutex<Option<UserRecord>>,
    /// Whether the open chat is a forum, whose messages are in topics.
    open_chat_is_forum: AtomicBool,
    /// Topics of the open chat when it is a forum, in topic list order.
    open_chat_topics: Mutex<Vec<TopicEntry>>,
    /// The open topic of a forum chat (0 = none).
    open_topic_id: AtomicI32,

    last_acknowledged_message_id: AtomicI64,
    from_message_id: AtomicI64,
    history_loading: AtomicBool,
}

impl Store {
    /// Wipes all cached chats, users, groups, messages, transfers, and account identity
    /// from memory (used on sign-out).
    pub fn clear(&self) {
        self.me.store(0, Ordering::Relaxed);
        self.open_chat_id.store(ChatId::NONE, Ordering::Relaxed);
        self.open_chat_is_forum.store(false, Ordering::Relaxed);
        self.open_topic_id.store(0, Ordering::Relaxed);
        self.last_acknowledged_message_id
            .store(0, Ordering::Relaxed);
        self.from_message_id.store(0, Ordering::Relaxed);
        self.history_loading.store(false, Ordering::Relaxed);
        self.files.lock().unwrap().clear();
        self.transfers.lock().unwrap().clear();
        self.activities.lock().unwrap().clear();
        self.users.lock().unwrap().clear();
        self.basic_groups.lock().unwrap().clear();
        self.supergroups.lock().unwrap().clear();
        self.chats.lock().unwrap().clear();
        self.chats_index.lock().unwrap().clear();
        self.archive_index.lock().unwrap().clear();
        self.users_full_info.lock().unwrap().clear();
        self.basic_groups_full_info.lock().unwrap().clear();
        self.supergroups_full_info.lock().unwrap().clear();
        *self.open_chat_messages.lock().unwrap() = OpenChatMessageStore::default();
        self.open_chat_pinned.lock().unwrap().clear();
        self.open_chat_sponsored.lock().unwrap().clear();
        *self.open_chat_user.lock().unwrap() = None;
        self.open_chat_topics.lock().unwrap().clear();
    }

    /// Users by id.
    pub fn users(&self) -> MutexGuard<'_, HashMap<i64, UserRecord>> {
        self.users.lock().unwrap()
    }
    /// Basic groups by id.
    pub fn basic_groups(&self) -> MutexGuard<'_, HashMap<i64, BasicGroupRecord>> {
        self.basic_groups.lock().unwrap()
    }
    /// Supergroups and channels by id.
    pub fn supergroups(&self) -> MutexGuard<'_, HashMap<i64, SupergroupRecord>> {
        self.supergroups.lock().unwrap()
    }
    /// Chats by id.
    pub fn chats(&self) -> MutexGuard<'_, HashMap<i64, ChatRecord>> {
        self.chats.lock().unwrap()
    }
    /// The main chat list, in order.
    pub fn chats_index(&self) -> MutexGuard<'_, BTreeSet<OrderedChat>> {
        self.chats_index.lock().unwrap()
    }
    /// The archive, in order.
    pub fn archive_index(&self) -> MutexGuard<'_, BTreeSet<OrderedChat>> {
        self.archive_index.lock().unwrap()
    }
    /// Users' full info by id.
    pub fn users_full_info(&self) -> MutexGuard<'_, HashMap<i64, UserFullRecord>> {
        self.users_full_info.lock().unwrap()
    }
    /// Basic groups' full info by id.
    pub fn basic_groups_full_info(&self) -> MutexGuard<'_, HashMap<i64, BasicGroupFullRecord>> {
        self.basic_groups_full_info.lock().unwrap()
    }
    /// Supergroups' full info by id.
    pub fn supergroups_full_info(&self) -> MutexGuard<'_, HashMap<i64, SupergroupFullRecord>> {
        self.supergroups_full_info.lock().unwrap()
    }

    /// Replaces `chat`'s positions and keeps `chats_index` / `archive_index` in sync.
    /// Callers must hold the `chats` lock when mutating `chat` so lock order stays
    /// `chats` -> `chats_index` / `archive_index`.
    pub fn set_chat_positions(&self, chat: &mut ChatRecord, positions: Vec<ChatPosition>) {
        let mut main = self.chats_index();
        let mut archive = self.archive_index();
        for position in &chat.positions {
            let entry = OrderedChat {
                chat_id: chat.id,
                position: position.clone(),
            };
            match position.list {
                TdChatList::Main => {
                    main.remove(&entry);
                }
                TdChatList::Archive => {
                    archive.remove(&entry);
                }
                TdChatList::Folder(_) => {}
            }
        }
        chat.positions = positions;
        for position in &chat.positions {
            if position.order == 0 {
                continue;
            }
            let entry = OrderedChat {
                chat_id: chat.id,
                position: position.clone(),
            };
            match position.list {
                TdChatList::Main => {
                    main.insert(entry);
                }
                TdChatList::Archive => {
                    archive.insert(entry);
                }
                TdChatList::Folder(_) => {}
            }
        }
    }

    /// Inserts or replaces a chat record and updates its list indices.
    pub fn upsert_chat(&self, mut chat: ChatRecord) {
        let positions = std::mem::take(&mut chat.positions);
        let mut chats = self.chats();
        if let Some(existing) = chats.get_mut(&chat.id) {
            self.set_chat_positions(existing, Vec::new());
        }
        self.set_chat_positions(&mut chat, positions);
        chats.insert(chat.id, chat);
    }

    /// Get the open chat ID (`ChatId::NONE` if no chat is open).
    pub fn open_chat_id(&self) -> ChatId {
        self.open_chat_id.load(Ordering::Relaxed)
    }

    /// Get the open chat ID as `i64` (`0` if no chat is open).
    pub fn open_chat_id_i64(&self) -> i64 {
        self.open_chat_id().as_i64()
    }

    /// The open chat's loaded messages.
    pub fn open_chat_messages(&self) -> MutexGuard<'_, OpenChatMessageStore> {
        self.open_chat_messages.lock().unwrap()
    }

    /// The logged-in user's id.
    pub fn me(&self) -> i64 {
        self.me.load(Ordering::Relaxed)
    }

    /// Where the next history load starts.
    pub fn from_message_id(&self) -> i64 {
        self.from_message_id.load(Ordering::Relaxed)
    }

    /// The other party of the open private chat.
    pub fn open_chat_user(&self) -> MutexGuard<'_, Option<UserRecord>> {
        self.open_chat_user.lock().unwrap()
    }

    /// The last message Telegram acknowledged receiving.
    pub fn last_acknowledged_message_id(&self) -> i64 {
        self.last_acknowledged_message_id.load(Ordering::Relaxed)
    }

    /// Sets the open private chat's other party.
    pub fn set_open_chat_user(&self, user: Option<UserRecord>) {
        *self.open_chat_user() = user;
    }

    /// Set the open chat ID (use `ChatId::NONE` to clear).
    pub fn set_open_chat_id(&self, chat_id: ChatId) {
        let prev = self.open_chat_id.load(Ordering::Relaxed);
        self.open_chat_id.store(chat_id, Ordering::Relaxed);
        if prev != chat_id {
            self.from_message_id.store(0, Ordering::Relaxed);
            self.history_loading.store(false, Ordering::Relaxed);
            self.evict_inactive_full_info(chat_id.as_i64());
        }
    }

    /// Evicts cached `*_full_info` blobs for inactive peers/groups so RAM stays
    /// bounded across long sessions, retaining only `me` and the active chat.
    pub fn evict_inactive_full_info(&self, active_chat_id: i64) {
        let me = self.me();
        let active_peer = self.chats().get(&active_chat_id).map(|c| c.peer);
        let keep_user = match active_peer {
            Some(ChatPeerKind::Private { user_id } | ChatPeerKind::Secret { user_id, .. }) => {
                Some(user_id)
            }
            _ => None,
        };
        let keep_basic = match active_peer {
            Some(ChatPeerKind::BasicGroup { group_id }) => Some(group_id),
            _ => None,
        };
        let keep_super = match active_peer {
            Some(ChatPeerKind::Supergroup { group_id, .. }) => Some(group_id),
            _ => None,
        };
        {
            let mut map = self.users_full_info();
            map.retain(|&id, _| id == me || keep_user == Some(id));
            map.shrink_to_fit();
        }
        {
            let mut map = self.basic_groups_full_info();
            map.retain(|&id, _| keep_basic == Some(id));
            map.shrink_to_fit();
        }
        {
            let mut map = self.supergroups_full_info();
            map.retain(|&id, _| keep_super == Some(id));
            map.shrink_to_fit();
        }
    }

    /// Set the open chat ID from `i64` (`0` = no chat).
    pub fn set_open_chat_id_i64(&self, chat_id: i64) {
        self.set_open_chat_id(ChatId::new(chat_id));
    }

    /// Points the store at `chat_id` (`0`: no chat), with nothing of it loaded yet.
    pub fn open_chat(&self, chat_id: i64) {
        self.set_open_chat_user(self.chat_user(chat_id));
        self.set_open_chat_id_i64(chat_id);
        self.set_open_chat_is_forum(self.is_forum(chat_id));
        self.set_open_chat_topics(Vec::new());
        self.set_open_chat_sponsored(Vec::new());
        self.show_topic(None);
    }

    /// Shows `topic_id` of the open forum (`None`: all of it), with nothing of it loaded yet.
    pub fn show_topic(&self, topic_id: Option<i32>) {
        self.set_open_topic_id(topic_id);
        self.clear_open_chat_messages();
        self.set_open_chat_pinned(Vec::new());
    }

    /// Forgets the open chat's messages and resets history pagination state.
    pub fn clear_open_chat_messages(&self) {
        let open_id = self.open_chat_id.load(Ordering::Relaxed);
        tracing::debug!(
            open_chat_id = open_id.as_i64(),
            "clearing open chat messages"
        );
        self.from_message_id.store(0, Ordering::Relaxed);
        self.history_loading.store(false, Ordering::Relaxed);
        self.open_chat_messages().clear();
    }

    /// Sets where the next history load starts.
    pub fn set_from_message_id(&self, from_message_id: i64) {
        self.from_message_id
            .store(from_message_id, Ordering::Relaxed);
    }

    // ----- Read-only API for UI -----

    /// Ordered message IDs for the open chat (oldest to newest).
    pub fn ordered_message_ids(&self) -> Vec<i64> {
        self.open_chat_messages().ordered_message_ids()
    }

    /// Single-lock snapshot of all messages for the open chat (oldest to newest).
    pub fn ordered_messages_snapshot(&self) -> Vec<MessageEntry> {
        self.open_chat_messages().ordered_messages()
    }

    /// Snapshot of pinned messages for the open chat (newest first).
    pub fn open_chat_pinned_snapshot(&self) -> Vec<MessageEntry> {
        self.open_chat_pinned.lock().unwrap().clone()
    }

    /// Replace pinned messages for the open chat.
    pub fn set_open_chat_pinned(&self, messages: Vec<MessageEntry>) {
        *self.open_chat_pinned.lock().unwrap() = messages;
    }

    /// Snapshot of sponsored messages for the open channel.
    pub fn open_chat_sponsored_snapshot(&self) -> Vec<SponsoredMessage> {
        self.open_chat_sponsored.lock().unwrap().clone()
    }

    /// Replace sponsored messages for the open channel.
    pub fn set_open_chat_sponsored(&self, messages: Vec<SponsoredMessage>) {
        *self.open_chat_sponsored.lock().unwrap() = messages;
    }

    /// Get a message by ID (clone).
    pub fn get_message(&self, id: i64) -> Option<MessageEntry> {
        self.open_chat_messages().get_message(id)
    }

    /// Oldest loaded message ID; `None` if empty.
    pub fn oldest_message_id(&self) -> Option<i64> {
        self.open_chat_messages().oldest_message_id()
    }

    /// Newest loaded message ID; `None` if empty.
    pub fn newest_message_id(&self) -> Option<i64> {
        self.open_chat_messages().newest_message_id()
    }

    /// True while a "load more history" request is in flight.
    pub fn is_history_loading(&self) -> bool {
        self.history_loading.load(Ordering::Acquire)
    }

    /// Set history loading flag.
    pub fn set_history_loading(&self, value: bool) {
        self.history_loading.store(value, Ordering::Release);
    }

    /// Sets the logged-in user's id.
    pub fn set_me(&self, me: i64) {
        self.me.store(me, Ordering::Relaxed);
    }

    /// Sets the last message Telegram acknowledged receiving.
    pub fn set_last_acknowledged_message_id(&self, message_id: i64) {
        self.last_acknowledged_message_id
            .store(message_id, Ordering::Relaxed);
    }

    /// Removes a message from the open chat.
    pub fn delete_message(&self, message_id: i64) {
        tracing::info!(message_id, "delete_message (local, user-initiated)");
        self.open_chat_messages().remove_message(message_id);
    }

    /// The open private chat's other party's status, e.g. `Online`; empty otherwise.
    pub fn open_chat_user_status(
        &self,
        today: jiff::civil::Date,
        tz: &jiff::tz::TimeZone,
    ) -> String {
        if let Some(user) = self.open_chat_user().as_ref() {
            return match user.status {
                UserStatusKind::Empty => String::new(),
                UserStatusKind::Online { .. } => t!("store-online").to_string(),
                status => t!("store-last-seen", when = status.status_text_at(today, tz)),
            };
        }
        String::new()
    }

    /// Whether the open chat is with a user who is online.
    pub fn open_chat_user_is_online(&self) -> bool {
        self.open_chat_user()
            .as_ref()
            .is_some_and(|user| user.status.is_online())
    }

    /// The open chat's loaded messages newer than the last read one.
    pub fn unread_messages(&self) -> Vec<i64> {
        let mut unread_messages: Vec<i64> = Vec::new();
        let last_read_id = self.last_read_inbox_message_id();
        for id in self.open_chat_messages().ordered_message_ids() {
            if id > last_read_id {
                unread_messages.push(id);
            }
        }
        unread_messages
    }

    /// The last read incoming message of the open chat or topic; `-1` when unknown.
    pub fn last_read_inbox_message_id(&self) -> i64 {
        if let Some(topic) = self.open_topic() {
            return topic.last_read_inbox_message_id;
        }
        if let Some(chat) = self.chats().get(&self.open_chat_id().as_i64()) {
            return chat.last_read_inbox_message_id;
        }
        -1
    }

    /// The last read outgoing message of the open chat or topic; `-1` when unknown.
    pub fn last_read_outbox_message_id(&self) -> i64 {
        if let Some(topic) = self.open_topic() {
            return topic.last_read_outbox_message_id;
        }
        if let Some(chat) = self.chats().get(&self.open_chat_id().as_i64()) {
            return chat.last_read_outbox_message_id;
        }
        -1
    }

    /// A chat's title, or else a user's first username or first name.
    pub fn try_name_from_chats_or_users(&self, user_id: i64) -> Option<String> {
        if let Some(name) = self.name_from_chats(user_id) {
            return Some(name);
        }
        if let Some(user) = self.users().get(&user_id) {
            if let Some(username) = user.active_usernames.first() {
                return Some(username.clone());
            }
            return Some(user.first_name.clone());
        }
        None
    }

    /// A chat's title.
    pub fn name_from_chats(&self, chat_id: i64) -> Option<String> {
        self.chats().get(&chat_id).map(|chat| chat.title.clone())
    }

    /// No message of the open chat is after this one.
    pub fn is_last(&self, message_id: i64) -> bool {
        let chats = self.chats();
        let chat = chats.get(&self.open_chat_id().as_i64());
        let last = chat.and_then(|chat| chat.last_message.as_ref());
        last.is_some_and(|last| last.id() == message_id)
    }

    /// Someone played a voice or round video message of the chat. Says whether that changes it where
    /// the chat is open, and in the chat list.
    pub fn hear(&self, chat_id: i64, message_id: i64) -> [bool; 2] {
        let shown = self.open_chat_id_i64() == chat_id && {
            let mut messages = self.open_chat_messages();
            let message = messages.get_message_mut(message_id);
            message.is_some_and(MessageEntry::hear)
        };
        let mut chats = self.chats();
        let last = chats
            .get_mut(&chat_id)
            .and_then(|chat| chat.last_message.as_mut())
            .filter(|last| last.id() == message_id);
        [shown, last.is_some_and(MessageEntry::hear)]
    }

    /// What kind the open chat is, for its icon.
    pub fn open_chat_kind(&self) -> Option<ChatKind> {
        let chats = self.chats();
        let chat = chats.get(&self.open_chat_id().as_i64())?;
        let user = match chat.peer {
            ChatPeerKind::Private { user_id } => self.users().get(&user_id).cloned(),
            _ => None,
        };
        Some(self.kind_of(chat, user.as_ref()))
    }

    fn kind_of(&self, chat: &ChatRecord, user: Option<&UserRecord>) -> ChatKind {
        match chat.peer {
            ChatPeerKind::Private { user_id } if user_id == self.me() => ChatKind::Saved,
            ChatPeerKind::Private { .. } if user.is_some_and(|u| u.kind == UserKind::Bot) => {
                ChatKind::Bot
            }
            ChatPeerKind::Private { .. } => ChatKind::Private,
            ChatPeerKind::Secret { .. } => ChatKind::Secret,
            ChatPeerKind::Supergroup {
                is_channel: true, ..
            } => ChatKind::Channel,
            ChatPeerKind::BasicGroup { .. } | ChatPeerKind::Supergroup { .. } => ChatKind::Group,
        }
    }

    /// Your own name, once known.
    pub fn my_name(&self) -> Option<String> {
        let me = self.me();
        (me != 0)
            .then(|| self.try_name_from_chats_or_users(me))
            .flatten()
            .filter(|name| !name.is_empty())
    }

    /// A user's full name, or a chat's title.
    pub fn sender_name(&self, sender: TdMessageSender) -> Option<String> {
        match sender {
            TdMessageSender::User(user_id) => self.users().get(&user_id).map(UserRecord::full_name),
            TdMessageSender::Chat(chat_id) => self.name_from_chats(chat_id),
        }
    }

    /// Who `sender` is in a few letters: a person's first name if they have one, or a chat's
    /// title.
    pub fn sender_first_name(&self, sender: TdMessageSender) -> Option<String> {
        let first = match sender {
            TdMessageSender::User(id) => self.users().get(&id).map(|user| user.first_name.clone()),
            TdMessageSender::Chat(_) => None,
        };
        let first = first.filter(|name| !name.is_empty());
        first.or_else(|| self.sender_name(sender))
    }

    /// A user's or chat's small profile photo, for incoming message avatars.
    pub fn sender_photo(&self, sender: TdMessageSender) -> Option<MediaFile> {
        match sender {
            TdMessageSender::User(user_id) => {
                // Drop the `users` guard before touching `chats` to keep lock order consistent.
                let from_user = self.users().get(&user_id).and_then(|u| u.photo.clone());
                from_user.or_else(|| self.chats().get(&user_id).and_then(|c| c.photo.clone()))
            }
            TdMessageSender::Chat(chat_id) => {
                self.chats().get(&chat_id).and_then(|c| c.photo.clone())
            }
        }
    }

    /// Describes a new message for a desktop notification; the text is left
    /// out unless `show_preview`.
    pub fn message_alert(
        &self,
        chat_id: i64,
        entry: &MessageEntry,
        show_preview: bool,
        is_silent: bool,
    ) -> MessageAlert {
        let chat_title = self.name_from_chats(chat_id).unwrap_or_default();
        let sender_name = (entry.sender_id() != chat_id)
            .then(|| self.sender_name(entry.sender()))
            .flatten()
            .filter(|name| !name.is_empty() && *name != chat_title);
        let is_mention = entry
            .content()
            .iter()
            .flatten()
            .any(|span| span.style.mention);
        MessageAlert {
            chat_id,
            message_id: entry.id(),
            chat_title,
            sender_name,
            text: show_preview.then(|| entry.message_content_to_string()),
            is_silent,
            is_mention,
        }
    }

    /// The open chat's title.
    pub fn name_of_open_chat_id(&self) -> Option<String> {
        self.chats()
            .get(&self.open_chat_id().as_i64())
            .map(|chat| chat.title.clone())
    }

    /// Whether a chat is a forum: a supergroup whose messages are split into topics.
    pub fn is_forum(&self, chat_id: i64) -> bool {
        let supergroup_id = match self.chats().get(&chat_id).map(|chat| chat.peer) {
            Some(ChatPeerKind::Supergroup {
                group_id,
                is_channel: false,
            }) => group_id,
            _ => return false,
        };
        self.supergroups()
            .get(&supergroup_id)
            .is_some_and(|group| group.is_forum)
    }

    /// Whether the open chat is a forum.
    pub fn open_chat_is_forum(&self) -> bool {
        self.open_chat_is_forum.load(Ordering::Relaxed)
    }

    /// Set together with the open chat, see [`Self::is_forum`].
    pub fn set_open_chat_is_forum(&self, is_forum: bool) {
        self.open_chat_is_forum.store(is_forum, Ordering::Relaxed);
    }

    /// Topics of the open forum chat, in topic list order.
    pub fn open_chat_topics_snapshot(&self) -> Vec<TopicEntry> {
        self.open_chat_topics.lock().unwrap().clone()
    }

    /// Replaces the open chat's topics.
    pub fn set_open_chat_topics(&self, mut topics: Vec<TopicEntry>) {
        sort_topics(&mut topics);
        *self.open_chat_topics.lock().unwrap() = topics;
    }

    /// The open topic of a forum chat, if any.
    pub fn open_topic_id(&self) -> Option<i32> {
        Some(self.open_topic_id.load(Ordering::Relaxed)).filter(|id| *id != 0)
    }

    /// Opens a topic of the open chat (`None` closes it).
    pub fn set_open_topic_id(&self, topic_id: Option<i32>) {
        self.open_topic_id
            .store(topic_id.unwrap_or(0), Ordering::Relaxed);
    }

    /// The open topic of a forum.
    pub fn open_topic(&self) -> Option<TopicEntry> {
        let topic_id = self.open_topic_id()?;
        self.open_chat_topics
            .lock()
            .unwrap()
            .iter()
            .find(|topic| topic.topic_id == topic_id)
            .cloned()
    }

    /// Someone started an action in a chat, or stopped it (`kind` None).
    /// True when the open chat's is affected.
    pub fn set_chat_activity(
        &self,
        chat_id: i64,
        sender: TdMessageSender,
        topic: Option<MessageTopicRef>,
        kind: Option<ActivityKind>,
        now: std::time::Instant,
    ) -> bool {
        let topic_id = topic.map(MessageTopicRef::forum_topic_id);
        let mut activities = self.activities.lock().unwrap();
        let entries = activities.entry(chat_id).or_default();
        entries.retain(|a| a.until > now && !(a.sender == sender && a.topic_id == topic_id));
        if let Some(kind) = kind {
            entries.insert(
                0,
                ChatActivity {
                    sender,
                    topic_id,
                    kind,
                    until: now + crate::model::ACTIVITY_TIMEOUT,
                },
            );
        }
        if entries.is_empty() {
            activities.remove(&chat_id);
        }
        chat_id == self.open_chat_id_i64()
    }

    /// What others are doing in the open chat (or topic) at `now`.
    pub fn open_chat_activity(&self, now: std::time::Instant) -> Option<String> {
        let chat_id = self.open_chat_id_i64();
        let shown: Vec<ChatActivity> = self
            .activities
            .lock()
            .unwrap()
            .get(&chat_id)?
            .iter()
            .filter(|a| a.until > now && a.sender != TdMessageSender::User(self.me()))
            .cloned()
            .collect();
        let names: Vec<(String, ActivityKind)> = shown
            .iter()
            .filter(|a| self.shows_topic_id(a.topic_id))
            .map(|a| {
                let name = self
                    .sender_name(a.sender)
                    .unwrap_or_else(|| t!("store-someone").to_owned());
                let first = name.split_whitespace().next().unwrap_or(&name).to_owned();
                (first, a.kind)
            })
            .collect();
        let named = !matches!(
            self.chat_state(chat_id).map(|state| state.kind),
            Some(ChatKind::Private | ChatKind::Secret | ChatKind::Bot)
        );
        crate::model::activity_text(&names, named)
    }

    /// The open topic, to search or list its messages.
    pub fn open_message_topic(&self) -> Option<MessageTopicRef> {
        self.open_topic_id().map(MessageTopicRef::Forum)
    }

    /// The open topic, to send messages to: none for the General topic, where
    /// messages without a topic go.
    pub fn open_send_topic(&self) -> Option<MessageTopicRef> {
        self.open_topic()
            .filter(|topic| !topic.is_general)
            .and(self.open_message_topic())
    }

    /// Whether a message of the open chat in `topic` is shown.
    pub fn shows_message_topic(&self, topic: Option<MessageTopicRef>) -> bool {
        self.shows_topic_id(topic.map(MessageTopicRef::forum_topic_id))
    }

    /// Whether a message of the open chat in `topic_id` is shown.
    pub fn shows_topic_id(&self, topic_id: Option<i32>) -> bool {
        match self.open_topic() {
            Some(open) => open.contains_topic_id(topic_id),
            None => !self.open_chat_is_forum(),
        }
    }

    /// A message arrived in the open forum chat: it becomes its topic's last
    /// message and moves the topic up. False when no topic has it.
    pub fn add_open_chat_topic_message(
        &self,
        topic: Option<MessageTopicRef>,
        message: &MessageEntry,
    ) -> bool {
        let topic_id = topic.map(MessageTopicRef::forum_topic_id);
        let unread = message.sender_id() != self.me() && !self.shows_topic_id(topic_id);
        let mut topics = self.open_chat_topics.lock().unwrap();
        let top = topics.iter().map(|t| t.order).max().unwrap_or(0);
        let Some(entry) = topics.iter_mut().find(|t| t.contains_topic_id(topic_id)) else {
            return false;
        };
        entry.last_message = Some(message.clone());
        entry.order = entry.order.max(top + 1);
        if unread {
            entry.unread_count += 1;
        }
        sort_topics(&mut topics);
        true
    }

    /// A topic of the open chat was created or renamed, opened or closed.
    pub fn set_open_chat_topic_info(&self, info: &TopicInfoUpdate) -> bool {
        if info.chat_id != self.open_chat_id().as_i64() {
            return false;
        }
        let mut topics = self.open_chat_topics.lock().unwrap();
        match topics.iter_mut().find(|t| t.topic_id == info.topic_id) {
            Some(entry) => {
                entry.name = info.name.clone();
                entry.is_general = info.is_general;
                entry.is_closed = info.is_closed;
                entry.is_hidden = info.is_hidden;
            }
            None => {
                let top = topics.iter().map(|t| t.order).max().unwrap_or(0);
                topics.push(TopicEntry {
                    chat_id: info.chat_id,
                    topic_id: info.topic_id,
                    order: top + 1,
                    name: info.name.clone(),
                    is_general: info.is_general,
                    is_closed: info.is_closed,
                    is_hidden: info.is_hidden,
                    ..TopicEntry::default()
                });
                sort_topics(&mut topics);
            }
        }
        true
    }

    /// A topic of the open chat was read, pinned or muted.
    pub fn update_open_chat_topic(&self, update: &TopicStateUpdate) -> bool {
        if update.chat_id != self.open_chat_id().as_i64() {
            return false;
        }
        let mut topics = self.open_chat_topics.lock().unwrap();
        let Some(entry) = topics.iter_mut().find(|t| t.topic_id == update.topic_id) else {
            return false;
        };
        entry.is_pinned = update.is_pinned;
        entry.unread_mention_count = update.unread_mention_count;
        entry.last_read_inbox_message_id = update.last_read_inbox_message_id;
        entry.last_read_outbox_message_id = update.last_read_outbox_message_id;
        entry.is_muted = update.is_muted;
        entry.draft = update.draft.clone();
        let last_id = entry.last_message.as_ref().map_or(0, MessageEntry::id);
        if update.last_read_inbox_message_id >= last_id {
            entry.unread_count = 0;
        }
        sort_topics(&mut topics);
        true
    }

    /// Build the main chat list for the UI. Locks `chats` before `chats_index`.
    pub fn chat_list(&self) -> Vec<ChatListEntry> {
        let chats = self.chats();
        let chats_index = self.chats_index();
        self.entries_of(&chats, &chats_index)
    }

    /// The chats of the Archive chat list, like [`Self::chat_list`].
    pub fn archived_chat_list(&self) -> Vec<ChatListEntry> {
        let chats = self.chats();
        let archive_index = self.archive_index();
        self.entries_of(&chats, &archive_index)
    }

    /// The state of a chat that the chat actions toggle; `None` for an unknown chat.
    pub fn chat_state(&self, chat_id: i64) -> Option<ChatState> {
        let chats = self.chats();
        let chat = chats.get(&chat_id)?;
        let user = match chat.peer {
            ChatPeerKind::Private { user_id } => self.users().get(&user_id).cloned(),
            _ => None,
        };
        let position = |list: TdChatList| chat.positions.iter().find(|p| p.list == list);
        let archived = position(TdChatList::Archive);
        Some(ChatState {
            chat_id,
            title: chat.title.clone(),
            kind: self.kind_of(chat, user.as_ref()),
            is_muted: chat.is_muted,
            is_archived: archived.is_some(),
            is_pinned: archived
                .or_else(|| position(TdChatList::Main))
                .is_some_and(|p| p.is_pinned),
            is_unread: chat.unread_count > 0 || chat.is_marked_as_unread,
            last_message_id: chat.last_message.as_ref().map_or(0, MessageEntry::id),
            is_blocked: chat.is_blocked,
            can_clear_history: chat.can_be_deleted_only_for_self
                || chat.can_be_deleted_for_all_users,
            can_clear_history_for_everyone: chat.can_be_deleted_for_all_users,
        })
    }

    /// The other party of a private or secret chat, if known.
    pub fn chat_user(&self, chat_id: i64) -> Option<UserRecord> {
        let user_id = match self.chats().get(&chat_id).map(|chat| chat.peer) {
            Some(ChatPeerKind::Private { user_id } | ChatPeerKind::Secret { user_id, .. }) => {
                user_id
            }
            _ => return None,
        };
        self.users().get(&user_id).cloned()
    }

    /// Whether all of `file` is on disk.
    pub fn has_file(&self, file: &MediaFile) -> bool {
        file.is_downloaded || self.files.lock().unwrap().contains(&file.id)
    }

    /// Notes that all of these files are on disk, or that they are no more.
    pub fn set_files(&self, file_ids: impl IntoIterator<Item = i32>, are_here: bool) {
        let mut files = self.files.lock().unwrap();
        for file_id in file_ids {
            if are_here {
                files.insert(file_id);
            } else {
                files.remove(&file_id);
            }
        }
    }

    /// Starts following a download of `media` for `purpose`.
    pub fn start_transfer(&self, media: &Media, purpose: TransferPurpose) {
        let started = self.transfers_started.fetch_add(1, Ordering::Relaxed);
        let mut transfers = self.transfers.lock().unwrap();
        let transfer = transfers
            .entry(media.file.id)
            .or_insert_with(|| Transfer::new(media.clone(), purpose, started));
        if matches!(
            transfer.state,
            TransferState::Cancelled | TransferState::Done
        ) {
            // Nothing of it was kept, or it was removed since
            transfer.downloaded = 0;
        }
        transfer.purpose = purpose;
        transfer.state = TransferState::Downloading;
        transfer.started = started;
    }

    /// A download being followed.
    pub fn transfer(&self, file_id: i32) -> Option<Transfer> {
        self.transfers.lock().unwrap().get(&file_id).cloned()
    }

    /// The downloads being followed, the latest started first.
    pub fn transfers(&self) -> Vec<Transfer> {
        let mut transfers: Vec<Transfer> =
            self.transfers.lock().unwrap().values().cloned().collect();
        transfers.sort_by_key(|t| std::cmp::Reverse(t.started));
        transfers
    }

    /// Sets the state of a followed download.
    pub fn set_transfer_state(&self, file_id: i32, state: TransferState) {
        if let Some(transfer) = self.transfers.lock().unwrap().get_mut(&file_id) {
            transfer.state = state;
        }
    }

    /// Applies progress of a file; returns whether it's a followed download.
    pub fn apply_file_progress(&self, file: &FileProgress) -> bool {
        self.set_files([file.file_id], file.is_downloading_completed);
        let mut transfers = self.transfers.lock().unwrap();
        let Some(transfer) = transfers.get_mut(&file.file_id) else {
            return false;
        };
        transfer.downloaded = file.downloaded_size;
        if file.size > 0 {
            transfer.size = file.size;
        } else if file.expected_size > 0 {
            transfer.size = file.expected_size;
        }
        if file.is_downloading_completed {
            transfer.state = TransferState::Done;
            transfer.media.file.local_path = file.local_path.clone();
            transfer.media.file.is_downloaded = true;
        }
        true
    }

    /// Stops following finished downloads (done, cancelled or failed).
    pub fn clear_finished_transfers(&self) {
        self.transfers
            .lock()
            .unwrap()
            .retain(|_, t| !t.is_finished());
    }

    /// Your profile as the edit popup starts it.
    pub fn my_profile_edit(&self) -> Option<ProfileEdit> {
        let me = self.me();
        let user = self.users().get(&me).cloned()?;
        let bio = self
            .users_full_info()
            .get(&me)
            .map(|full| full.bio.clone())
            .unwrap_or_default();
        Some(ProfileEdit {
            first_name: user.first_name,
            last_name: user.last_name,
            bio,
            username: user.editable_username,
        })
    }

    /// Whose full info the profile of `chat_id` shows; `None` for an unknown chat.
    pub fn profile_source(&self, chat_id: i64) -> Option<ProfileSource> {
        let me = self.me();
        let chats = self.chats();
        let Some(chat) = chats.get(&chat_id) else {
            return (me != 0 && chat_id == me).then_some(ProfileSource::User(me));
        };
        Some(match chat.peer {
            ChatPeerKind::Private { user_id } | ChatPeerKind::Secret { user_id, .. } => {
                ProfileSource::User(user_id)
            }
            ChatPeerKind::BasicGroup { group_id } => ProfileSource::BasicGroup(group_id),
            ChatPeerKind::Supergroup { group_id, .. } => ProfileSource::Supergroup(group_id),
        })
    }

    /// The profile of a chat from what's cached; `None` for an unknown chat.
    pub fn profile(
        &self,
        chat_id: i64,
        today: jiff::civil::Date,
        tz: &jiff::tz::TimeZone,
    ) -> Option<Profile> {
        let source = self.profile_source(chat_id)?;
        let (title, kind) = {
            let chats = self.chats();
            match chats.get(&chat_id) {
                Some(chat) => {
                    let user = match source {
                        ProfileSource::User(user_id) => self.users().get(&user_id).cloned(),
                        _ => None,
                    };
                    (chat.title.clone(), self.kind_of(chat, user.as_ref()))
                }
                None => (String::new(), ChatKind::Saved),
            }
        };
        let mut profile = Profile {
            chat_id,
            kind,
            name: title,
            id: chat_id,
            ..Profile::default()
        };
        match source {
            ProfileSource::User(user_id) => {
                profile.id = user_id;
                profile.is_me = user_id == self.me();
                if let Some(user) = self.users().get(&user_id) {
                    let name = user.full_name();
                    if !name.is_empty() {
                        profile.name = name;
                    }
                    profile.usernames = user.active_usernames.clone();
                    profile.phone_number = user.phone_number.clone();
                    profile.status = match user.kind {
                        UserKind::Bot => String::new(),
                        _ if profile.is_me => t!("status-online").to_owned(),
                        _ => user.status.status_text_at(today, tz),
                    };
                }
                if let Some(full) = self.users_full_info().get(&user_id) {
                    profile.is_loaded = true;
                    profile.bio = if !full.bot_description.is_empty() {
                        full.bot_description.clone()
                    } else {
                        full.bio.clone()
                    };
                    profile.birthdate = full.birthdate.clone();
                }
            }
            ProfileSource::BasicGroup(group_id) => {
                let members = self.basic_groups().get(&group_id).map(|g| g.member_count);
                if let Some(full) = self.basic_groups_full_info().get(&group_id) {
                    profile.is_loaded = true;
                    profile.bio = full.description.clone();
                }
                profile.status = members.map(member_count_text).unwrap_or_default();
            }
            ProfileSource::Supergroup(group_id) => {
                let mut members = 0;
                if let Some(group) = self.supergroups().get(&group_id) {
                    profile.usernames = group.active_usernames.clone();
                    members = group.member_count;
                }
                if let Some(full) = self.supergroups_full_info().get(&group_id) {
                    profile.is_loaded = true;
                    profile.bio = full.description.clone();
                    members = members.max(full.member_count);
                }
                profile.status = member_count_text(members);
            }
        }
        Some(profile)
    }

    /// The text of the unsent message of a chat, or of a topic of the open chat.
    pub fn draft(&self, chat_id: i64, topic_id: Option<i32>) -> String {
        match topic_id {
            Some(topic_id) => self
                .open_chat_topics
                .lock()
                .unwrap()
                .iter()
                .find(|topic| topic.chat_id == chat_id && topic.topic_id == topic_id)
                .map(|topic| topic.draft.clone())
                .unwrap_or_default(),
            None => self
                .chats()
                .get(&chat_id)
                .map(|chat| chat.draft.clone())
                .unwrap_or_default(),
        }
    }

    /// The pinned chats of the main chat list, or of the archive, top first.
    pub fn pinned_chat_ids(&self, archived: bool) -> Vec<i64> {
        let index = if archived {
            self.archive_index()
        } else {
            self.chats_index()
        };
        index
            .iter()
            .filter(|chat| chat.position.is_pinned)
            .map(|chat| chat.chat_id)
            .collect()
    }

    /// Whether a chat is in the Archive chat list.
    pub fn is_archived(&self, chat_id: i64) -> bool {
        self.archive_index()
            .iter()
            .any(|ord_chat| ord_chat.chat_id == chat_id)
    }

    /// Resolves a [`ForwardOrigin`] into a human-readable author/channel label.
    pub fn forward_origin_label(&self, origin: &ForwardOrigin) -> String {
        match origin {
            ForwardOrigin::User(uid) => self
                .sender_name(TdMessageSender::User(*uid))
                .unwrap_or_else(|| t!("store-user", id = uid)),
            ForwardOrigin::HiddenUser(name) => {
                if name.trim().is_empty() {
                    t!("store-hidden-user").to_owned()
                } else {
                    name.clone()
                }
            }
            ForwardOrigin::Chat { chat_id, signature }
            | ForwardOrigin::Channel { chat_id, signature } => {
                let title = self
                    .chats()
                    .get(chat_id)
                    .map(|c| c.title.clone())
                    .filter(|t| !t.is_empty())
                    .unwrap_or_else(|| t!("store-channel", id = chat_id));
                if signature.trim().is_empty() {
                    title
                } else {
                    format!("{title} ({signature})")
                }
            }
        }
    }

    /// Returns the `last_read_inbox_message_id` for the currently open chat (`0` if unknown).
    pub fn open_chat_last_read_inbox(&self) -> i64 {
        let id = self.open_chat_id_i64();
        self.chats()
            .get(&id)
            .map(|c| c.last_read_inbox_message_id)
            .unwrap_or(0)
    }

    /// Returns `(unread_count, unread_mention_count)` for the currently open chat.
    pub fn open_chat_unread_counts(&self) -> (i32, i32) {
        let id = self.open_chat_id_i64();
        self.chats()
            .get(&id)
            .map(|c| (c.unread_count, c.unread_mention_count))
            .unwrap_or((0, 0))
    }

    /// Returns the number of unread reactions in the currently open chat.
    pub fn open_chat_unread_reactions(&self) -> i32 {
        let id = self.open_chat_id_i64();
        self.chats()
            .get(&id)
            .map(|c| c.unread_reaction_count)
            .unwrap_or(0)
    }

    /// Returns a lightweight preview of members for a group/supergroup Info panel.
    pub fn chat_members_preview(
        &self,
        chat_id: i64,
        today: jiff::civil::Date,
        tz: &jiff::tz::TimeZone,
    ) -> Vec<MemberPreview> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();

        let basic_group_id = self.chats().get(&chat_id).and_then(|c| match c.peer {
            ChatPeerKind::BasicGroup { group_id } => Some(group_id),
            _ => None,
        });

        if let Some(bg_id) = basic_group_id {
            let member_pairs: Vec<(i64, Option<String>)> = self
                .basic_groups_full_info()
                .get(&bg_id)
                .map(|info| {
                    info.members
                        .iter()
                        .map(|m| (m.user_id, m.role.clone()))
                        .collect()
                })
                .unwrap_or_default();

            let users = self.users();
            for (uid, role) in member_pairs.into_iter().take(24) {
                if !seen.insert(uid) {
                    continue;
                }
                if let Some(u) = users.get(&uid) {
                    let name = u.full_name();
                    let is_online = u.status.is_online();
                    let status = if is_online {
                        t!("status-online").to_owned()
                    } else {
                        u.status.status_text_at(today, tz)
                    };
                    out.push(MemberPreview {
                        user_id: uid,
                        name: if name.is_empty() {
                            t!("store-user", id = uid)
                        } else {
                            name
                        },
                        status,
                        is_online,
                        role,
                    });
                }
            }
        }

        let in_group = self
            .chat_state(chat_id)
            .is_some_and(|chat| chat.kind == ChatKind::Group);
        if out.is_empty() && in_group && self.open_chat_id_i64() == chat_id {
            let msgs = self.ordered_messages_snapshot();
            let users = self.users();
            for m in msgs.iter().rev() {
                let TdMessageSender::User(uid) = m.sender() else {
                    continue;
                };
                if !seen.insert(uid) {
                    continue;
                }
                if let Some(u) = users.get(&uid) {
                    let name = u.full_name();
                    let is_online = u.status.is_online();
                    let status = if is_online {
                        t!("status-online").to_owned()
                    } else {
                        u.status.status_text_at(today, tz)
                    };
                    out.push(MemberPreview {
                        user_id: uid,
                        name: if name.is_empty() {
                            t!("store-user", id = uid)
                        } else {
                            name
                        },
                        status,
                        is_online,
                        role: None,
                    });
                }
                if out.len() >= 16 {
                    break;
                }
            }
        }
        out
    }

    /// The row standing for the archive at the top of the main chat list.
    pub fn archive_entry(&self) -> Option<ChatListEntry> {
        let archived = self.archived_chat_list();
        if archived.is_empty() {
            return None;
        }
        let unread: Vec<&ChatListEntry> = archived
            .iter()
            .filter(|chat| chat.unread_count > 0 || chat.is_marked_as_unread)
            .collect();
        let names: Vec<&str> = archived
            .iter()
            .map(|chat| chat.chat_name.as_str())
            .filter(|name| !name.is_empty())
            .take(ARCHIVE_PREVIEW_CHATS)
            .collect();
        Some(ChatListEntry {
            chat_name: archive_name().to_owned(),
            kind: ChatKind::Archive,
            last_message: archived
                .iter()
                .filter_map(|chat| chat.last_message.as_ref())
                .max_by_key(|message| message.timestamp())
                .cloned(),
            summary: Some(names.join(", ")),
            unread_count: i32::try_from(unread.len()).unwrap_or(i32::MAX),
            unread_mention_count: archived.iter().fold(0i32, |acc, chat| {
                acc.saturating_add(chat.unread_mention_count)
            }),
            is_muted: unread.iter().all(|chat| chat.is_muted),
            ..ChatListEntry::default()
        })
    }

    fn entries_of(
        &self,
        chats: &HashMap<i64, ChatRecord>,
        index: &BTreeSet<OrderedChat>,
    ) -> Vec<ChatListEntry> {
        let users = self.users();
        let mut chat_list = Vec::with_capacity(index.len());
        for ord_chat in index.iter() {
            let mut entry = ChatListEntry {
                chat_id: ord_chat.chat_id,
                is_pinned: ord_chat.position.is_pinned,
                ..ChatListEntry::default()
            };
            if let Some(chat) = chats.get(&ord_chat.chat_id) {
                entry.is_marked_as_unread = chat.is_marked_as_unread;
                entry.chat_name = chat.title.clone();
                entry.last_read_inbox_message_id = Some(chat.last_read_inbox_message_id);
                entry.last_read_outbox_message_id = Some(chat.last_read_outbox_message_id);
                entry.unread_count = chat.unread_count;
                entry.last_message = chat.last_message.clone();
                entry.unread_mention_count = chat.unread_mention_count;
                entry.draft = chat.draft.clone();
                entry.is_muted = chat.is_muted;
                let private_user = if let ChatPeerKind::Private { user_id } = chat.peer {
                    entry.user_id = Some(user_id);
                    users.get(&user_id)
                } else {
                    None
                };
                entry.is_online = private_user.is_some_and(|u| u.status.is_online());
                entry.kind = self.kind_of(chat, private_user);
                entry.photo = chat.photo.clone();
            }
            chat_list.push(entry);
        }
        chat_list
    }
}

impl Default for Store {
    fn default() -> Self {
        Self {
            files: Mutex::default(),
            transfers: Mutex::default(),
            transfers_started: AtomicU64::new(0),
            activities: Mutex::default(),
            users: Mutex::default(),
            basic_groups: Mutex::default(),
            supergroups: Mutex::default(),
            chats: Mutex::default(),
            chats_index: Mutex::default(),
            archive_index: Mutex::default(),
            users_full_info: Mutex::default(),
            basic_groups_full_info: Mutex::default(),
            supergroups_full_info: Mutex::default(),
            me: AtomicI64::new(0),
            open_chat_id: AtomicChatId::new(ChatId::NONE),
            open_chat_messages: Mutex::default(),
            open_chat_pinned: Mutex::default(),
            open_chat_sponsored: Mutex::default(),
            open_chat_user: Mutex::default(),
            open_chat_is_forum: AtomicBool::new(false),
            open_chat_topics: Mutex::default(),
            open_topic_id: AtomicI32::new(0),
            last_acknowledged_message_id: AtomicI64::new(0),
            from_message_id: AtomicI64::new(0),
            history_loading: AtomicBool::new(false),
        }
    }
}

fn sort_topics(topics: &mut [TopicEntry]) {
    topics.sort_by(|a, b| {
        b.is_pinned
            .cmp(&a.is_pinned)
            .then_with(|| b.order.cmp(&a.order))
            .then_with(|| a.topic_id.cmp(&b.topic_id))
    });
}
