//! In-memory Telegram state: everything TDLib told us, plus the open chat session.
//!
//! The client's update loop writes here; the UI reads through the accessors.

use std::collections::{BTreeSet, HashMap};
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicI64, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard};

use tdlib_rs::{
    enums::{BlockList, ChatList, ChatType, MessageTopic, UserStatus, UserType},
    types::{
        BasicGroup, BasicGroupFullInfo, Chat, ForumTopicInfo, Message, MessageTopicForum,
        SecretChat, Supergroup, SupergroupFullInfo, UpdateForumTopic, User, UserFullInfo,
    },
};

use crate::convert::{
    OrderedChat, apply_topic_info, apply_topic_update, birthdate_text, draft_text,
    media_file_from_td, message_entry_from_td, topic_id_from_td, user_status_text,
};
use tgrs_core::model::{
    ActivityKind, ChatActivity, ChatKind, ChatListEntry, ChatState, ForwardOrigin, Media,
    MemberPreview, MessageAlert, MessageEntry, Profile, ProfileEdit, ProfileSource,
    TdMessageSender, TopicEntry, Transfer, TransferPurpose, TransferState,
    ids::{AtomicChatId, AtomicMessageId, ChatId, MessageId},
    profile::member_count_text,
};

#[cfg(test)]
mod tests;

pub use tgrs_core::open_chat::OpenChatMessageStore;

/// The name of the row standing for the archive in the main chat list.
pub const ARCHIVE_NAME: &str = "Archived chats";
/// Archived chats named in the archive row's preview at most.
const ARCHIVE_PREVIEW_CHATS: usize = 10;

/// What TDLib told the client, shared with the UI: chats, users and the open chat.
#[derive(Debug)]
pub struct Store {
    /// Downloads the user started, by file ID.
    transfers: Mutex<HashMap<i32, Transfer>>,
    /// Counts started downloads, to list newer first.
    transfers_started: AtomicU64,
    /// The next message goes without sound.
    send_silently: AtomicBool,
    /// What others are doing in each chat, latest first.
    activities: Mutex<HashMap<i64, Vec<ChatActivity>>>,
    users: Mutex<HashMap<i64, User>>,
    basic_groups: Mutex<HashMap<i64, BasicGroup>>,
    supergroups: Mutex<HashMap<i64, Supergroup>>,
    secret_chats: Mutex<HashMap<i32, SecretChat>>,
    chats: Mutex<HashMap<i64, Chat>>,

    // Ordered
    chats_index: Mutex<BTreeSet<OrderedChat>>,
    /// Chats of the Archive chat list, ordered like `chats_index`.
    archive_index: Mutex<BTreeSet<OrderedChat>>,

    users_full_info: Mutex<HashMap<i64, UserFullInfo>>,
    basic_groups_full_info: Mutex<HashMap<i64, BasicGroupFullInfo>>,
    supergroups_full_info: Mutex<HashMap<i64, SupergroupFullInfo>>,

    me: AtomicI64,
    open_chat_id: AtomicChatId,
    /// Message cache and view window for the open chat.
    open_chat_messages: Mutex<OpenChatMessageStore>,
    /// Pinned messages for the open chat (newest pin first). Cleared when switching chats
    /// (see chat list) or replaced by [`Self::set_open_chat_pinned`]. Not cleared when only the
    /// message cache is cleared (e.g. jump-to-message reload).
    open_chat_pinned: Mutex<Vec<MessageEntry>>,
    open_chat_user: Mutex<Option<User>>,
    /// Whether the open chat is a forum, whose messages are in topics.
    open_chat_is_forum: AtomicBool,
    /// Topics of the open chat when it is a forum, in topic list order.
    open_chat_topics: Mutex<Vec<TopicEntry>>,
    /// The open topic of a forum chat (0 = none); its messages are the open chat's.
    open_topic_id: AtomicI32,

    last_acknowledged_message_id: AtomicI64,

    /// The message id from which to start loading the chat history (set by backend when appending).
    from_message_id: AtomicI64,

    /// True while a "load more history" request is in flight; avoids duplicate requests.
    history_loading: AtomicBool,

    /// After JumpToMessage completes, ChatWindow should select this message_id (MessageId::NONE = none).
    jump_target_message_id: AtomicMessageId,

    /// reply message id (MessageId::NONE = no reply)
    reply_message_id: AtomicMessageId,
    /// reply message text
    reply_message_text: Mutex<String>,
}

impl Store {
    /// Users by id.
    pub fn users(&self) -> MutexGuard<'_, HashMap<i64, User>> {
        self.users.lock().unwrap()
    }
    /// Basic groups by id.
    pub fn basic_groups(&self) -> MutexGuard<'_, HashMap<i64, BasicGroup>> {
        self.basic_groups.lock().unwrap()
    }
    /// Supergroups and channels by id.
    pub fn supergroups(&self) -> MutexGuard<'_, HashMap<i64, Supergroup>> {
        self.supergroups.lock().unwrap()
    }
    /// Secret chats by id.
    pub fn secret_chats(&self) -> MutexGuard<'_, HashMap<i32, SecretChat>> {
        self.secret_chats.lock().unwrap()
    }
    /// Chats by id.
    pub fn chats(&self) -> MutexGuard<'_, HashMap<i64, Chat>> {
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
    pub fn users_full_info(&self) -> MutexGuard<'_, HashMap<i64, UserFullInfo>> {
        self.users_full_info.lock().unwrap()
    }
    /// Basic groups' full info by id.
    pub fn basic_groups_full_info(&self) -> MutexGuard<'_, HashMap<i64, BasicGroupFullInfo>> {
        self.basic_groups_full_info.lock().unwrap()
    }
    /// Supergroups' full info by id.
    pub fn supergroups_full_info(&self) -> MutexGuard<'_, HashMap<i64, SupergroupFullInfo>> {
        self.supergroups_full_info.lock().unwrap()
    }
    /// Get the open chat ID (ChatId::NONE if no chat is open).
    pub fn open_chat_id(&self) -> ChatId {
        self.open_chat_id.load(Ordering::Relaxed)
    }

    /// Get the open chat ID as i64 (0 if no chat is open). For backward compatibility.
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
    pub fn open_chat_user(&self) -> MutexGuard<'_, Option<User>> {
        self.open_chat_user.lock().unwrap()
    }
    /// The last message Telegram acknowledged receiving.
    pub fn last_acknowledged_message_id(&self) -> i64 {
        self.last_acknowledged_message_id.load(Ordering::Relaxed)
    }

    /// Sets the open private chat's other party.
    pub fn set_open_chat_user(&self, user: Option<User>) {
        *self.open_chat_user() = user;
    }

    /// Set the open chat ID (use ChatId::NONE to clear).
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
        let active_target = self.chats().get(&active_chat_id).map(|c| c.r#type.clone());
        let keep_user = match &active_target {
            Some(ChatType::Private(p)) => Some(p.user_id),
            Some(ChatType::Secret(s)) => Some(s.user_id),
            _ => None,
        };
        let keep_basic = match &active_target {
            Some(ChatType::BasicGroup(b)) => Some(b.basic_group_id),
            _ => None,
        };
        let keep_super = match &active_target {
            Some(ChatType::Supergroup(s)) => Some(s.supergroup_id),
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

    /// Set the open chat ID from i64 (0 = no chat). For backward compatibility.
    pub fn set_open_chat_id_i64(&self, chat_id: i64) {
        self.set_open_chat_id(ChatId::new(chat_id));
    }

    /// Points the store at `chat_id` (0: no chat), with nothing of it loaded yet.
    pub fn open_chat(&self, chat_id: i64) {
        self.set_open_chat_user(self.chat_user(chat_id));
        self.set_open_chat_id_i64(chat_id);
        self.set_open_chat_is_forum(self.is_forum(chat_id));
        self.set_open_chat_topics(Vec::new());
        self.show_topic(None);
    }

    /// Shows `topic_id` of the open forum (None: all of it), with nothing of it loaded yet.
    pub fn show_topic(&self, topic_id: Option<i32>) {
        self.set_open_topic_id(topic_id);
        self.clear_open_chat_messages();
        self.set_open_chat_pinned(Vec::new());
        self.set_jump_target_message_id_i64(0);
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

    /// Ordered message IDs for the open chat (oldest to newest). UI uses this to build the list.
    pub fn ordered_message_ids(&self) -> Vec<i64> {
        self.open_chat_messages().ordered_message_ids()
    }

    /// Single-lock snapshot of all messages for the open chat (oldest to newest). Use in UI draw
    /// to avoid TOCTOU: ordered_message_ids() then get_message(id) can see a cleared store between calls.
    pub fn ordered_messages_snapshot(&self) -> Vec<MessageEntry> {
        self.open_chat_messages().ordered_messages()
    }

    /// Snapshot of pinned messages for the open chat (newest first, as set by the backend).
    pub fn open_chat_pinned_snapshot(&self) -> Vec<MessageEntry> {
        self.open_chat_pinned.lock().unwrap().clone()
    }

    /// Replace pinned messages for the open chat (backend / load task).
    pub fn set_open_chat_pinned(&self, messages: Vec<MessageEntry>) {
        *self.open_chat_pinned.lock().unwrap() = messages;
    }

    /// Get a message by ID (clone). UI read-only.
    pub fn get_message(&self, id: i64) -> Option<MessageEntry> {
        self.open_chat_messages().get_message(id)
    }

    /// Oldest loaded message ID; None if empty.
    pub fn oldest_message_id(&self) -> Option<i64> {
        self.open_chat_messages().oldest_message_id()
    }

    /// Newest loaded message ID; None if empty.
    pub fn newest_message_id(&self) -> Option<i64> {
        self.open_chat_messages().newest_message_id()
    }

    /// True while a "load more history" request is in flight.
    pub fn is_history_loading(&self) -> bool {
        self.history_loading.load(Ordering::Acquire)
    }

    /// Set history loading flag (backend/task only).
    pub fn set_history_loading(&self, value: bool) {
        self.history_loading.store(value, Ordering::Release);
    }

    /// Jump target message ID (set by run loop after JumpToMessage; ChatWindow selects it).
    /// Returns MessageId::NONE if no jump target is set.
    pub fn jump_target_message_id(&self) -> MessageId {
        self.jump_target_message_id.load(Ordering::Relaxed)
    }

    /// Jump target message ID as i64 (-1 if none). For backward compatibility.
    pub fn jump_target_message_id_i64(&self) -> i64 {
        self.jump_target_message_id().as_i64()
    }

    /// Set jump target (run loop only). Use MessageId::NONE to clear.
    pub fn set_jump_target_message_id(&self, message_id: MessageId) {
        self.jump_target_message_id
            .store(message_id, Ordering::Release);
    }

    /// Set jump target from i64 (-1 = none). For backward compatibility.
    pub fn set_jump_target_message_id_i64(&self, message_id: i64) {
        self.set_jump_target_message_id(MessageId::new(message_id));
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

    // This is used to know if a message is being replied to.
    /// Set reply message (use MessageId::NONE to clear).
    pub fn set_reply_message(&self, message_id: MessageId, text: String) {
        self.reply_message_id.store(message_id, Ordering::Relaxed);
        *self.reply_message_text.lock().unwrap() = text;
    }

    /// Whether the next message goes without sound.
    pub fn sends_silently(&self) -> bool {
        self.send_silently.load(Ordering::Relaxed)
    }

    /// Makes the next message go without sound, or not.
    pub fn set_send_silently(&self, silent: bool) {
        self.send_silently.store(silent, Ordering::Relaxed);
    }

    /// Whether the message being sent goes without sound; the next one has
    /// sound again.
    pub fn take_send_silently(&self) -> bool {
        self.send_silently.swap(false, Ordering::Relaxed)
    }

    /// Clears the message being replied to.
    pub fn clear_reply_message(&self) {
        self.set_reply_message(MessageId::NONE, String::new());
    }

    /// Set reply message from i64 (-1 = no reply). For backward compatibility.
    pub fn set_reply_message_i64(&self, message_id: i64, text: String) {
        self.set_reply_message(MessageId::new(message_id), text);
    }

    /// Removes a message from the open chat.
    pub fn delete_message(&self, message_id: i64) {
        tracing::info!(message_id, "delete_message (local, user-initiated)");
        self.open_chat_messages().remove_message(message_id);
    }

    /// The open private chat's other party's status, e.g. `Online`; empty otherwise.
    pub fn open_chat_user_status(&self) -> String {
        if let Some(user) = self.open_chat_user().as_ref() {
            // The profile's wording (`user_status_text`), after "Last seen".
            return match &user.status {
                UserStatus::Empty => String::new(),
                UserStatus::Online(_) => "Online".to_string(),
                status => format!("Last seen {}", user_status_text(status)),
            };
        }
        "".to_string()
    }

    /// The open chat's loaded messages newer than the last read one.
    pub fn unread_messages(&self) -> Vec<i64> {
        let mut unread_messages: Vec<i64> = Vec::new();
        let last_read_id = self.last_read_inbox_message_id();

        // Only include messages newer than the last read message
        for id in self.open_chat_messages().ordered_message_ids() {
            if id > last_read_id {
                unread_messages.push(id);
            }
        }
        unread_messages
    }

    /// The last read incoming message of the open chat or topic; -1 when unknown.
    pub fn last_read_inbox_message_id(&self) -> i64 {
        if let Some(topic) = self.open_topic() {
            return topic.last_read_inbox_message_id;
        }
        let opened_chat = self.chats().get(&self.open_chat_id().as_i64()).cloned();
        if let Some(opened_chat) = opened_chat {
            return opened_chat.last_read_inbox_message_id;
        }
        -1
    }

    /// The last read outgoing message of the open chat or topic; -1 when unknown.
    pub fn last_read_outbox_message_id(&self) -> i64 {
        if let Some(topic) = self.open_topic() {
            return topic.last_read_outbox_message_id;
        }
        let opened_chat = self.chats().get(&self.open_chat_id().as_i64()).cloned();
        if let Some(opened_chat) = opened_chat {
            return opened_chat.last_read_outbox_message_id;
        }
        -1
    }

    /// A chat's title, or else a user's first username or first name.
    pub fn try_name_from_chats_or_users(&self, user_id: i64) -> Option<String> {
        if self.name_from_chats(user_id).is_some() {
            return self.name_from_chats(user_id);
        }
        if let Some(user) = self.users().get(&user_id) {
            match user.usernames.as_ref() {
                Some(usernames) => {
                    if let Some(username) = usernames.active_usernames.first() {
                        return Some(username.clone());
                    }
                }
                None => {
                    return Some(user.first_name.clone());
                }
            }
        }
        None
    }

    /// A chat's title.
    pub fn name_from_chats(&self, chat_id: i64) -> Option<String> {
        if let Some(chat) = self.chats().get(&chat_id) {
            return Some(chat.title.clone());
        }
        None
    }

    /// Get reply message ID (MessageId::NONE if no reply).
    pub fn reply_message_id(&self) -> MessageId {
        self.reply_message_id.load(Ordering::Relaxed)
    }

    /// Get reply message ID as i64 (-1 if no reply). For backward compatibility.
    pub fn reply_message_id_i64(&self) -> i64 {
        self.reply_message_id().as_i64()
    }

    /// The text of the message being replied to.
    pub fn reply_message_text(&self) -> MutexGuard<'_, String> {
        self.reply_message_text.lock().unwrap()
    }

    /// What kind the open chat is, for its icon.
    pub fn open_chat_kind(&self) -> Option<ChatKind> {
        let chats = self.chats();
        let chat = chats.get(&self.open_chat_id().as_i64())?;
        let user = match &chat.r#type {
            ChatType::Private(p) => self.users().get(&p.user_id).cloned(),
            _ => None,
        };
        Some(self.kind_of(chat, user.as_ref()))
    }

    /// `user` is the other party of a private chat.
    fn kind_of(&self, chat: &Chat, user: Option<&User>) -> ChatKind {
        match &chat.r#type {
            ChatType::Private(p) if p.user_id == self.me() => ChatKind::Saved,
            ChatType::Private(_) if user.is_some_and(|u| matches!(u.r#type, UserType::Bot(_))) => {
                ChatKind::Bot
            }
            ChatType::Private(_) => ChatKind::Private,
            ChatType::Secret(_) => ChatKind::Secret,
            ChatType::Supergroup(group) if group.is_channel => ChatKind::Channel,
            ChatType::BasicGroup(_) | ChatType::Supergroup(_) => ChatKind::Group,
        }
    }

    /// Your own name, once TDLib has sent it.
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
            TdMessageSender::User(user_id) => self.users().get(&user_id).map(|user| {
                format!("{} {}", user.first_name, user.last_name)
                    .trim()
                    .to_owned()
            }),
            TdMessageSender::Chat(chat_id) => self.name_from_chats(chat_id),
        }
    }

    /// Describes a new message for a desktop notification; the text is left
    /// out unless `show_preview`.
    pub fn message_alert(
        &self,
        message: &Message,
        show_preview: bool,
        is_silent: bool,
    ) -> MessageAlert {
        let entry = message_entry_from_td(message);
        let chat_title = self.name_from_chats(message.chat_id).unwrap_or_default();
        // Private and secret chats and channels are named after their only sender
        let sender_name = (entry.sender_id() != message.chat_id)
            .then(|| self.sender_name(entry.sender()))
            .flatten()
            .filter(|name| !name.is_empty() && *name != chat_title);
        MessageAlert {
            chat_id: message.chat_id,
            message_id: message.id,
            chat_title,
            sender_name,
            text: show_preview.then(|| entry.message_content_to_string()),
            is_silent,
        }
    }

    /// The open chat's title.
    pub fn name_of_open_chat_id(&self) -> Option<String> {
        if let Some(chat) = self.chats().get(&self.open_chat_id().as_i64()) {
            return Some(chat.title.clone());
        }
        None
    }

    /// Whether a chat is a forum: a supergroup whose messages are split into topics.
    pub fn is_forum(&self, chat_id: i64) -> bool {
        let supergroup_id = match self.chats().get(&chat_id).map(|chat| &chat.r#type) {
            Some(ChatType::Supergroup(group)) if !group.is_channel => group.supergroup_id,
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

    /// Replaces the open chat's topics (backend / load task).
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
        topic: Option<MessageTopic>,
        kind: Option<ActivityKind>,
        now: std::time::Instant,
    ) -> bool {
        let topic_id = topic_id_from_td(topic.as_ref());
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
                    until: now + tgrs_core::model::ACTIVITY_TIMEOUT,
                },
            );
        }
        if entries.is_empty() {
            activities.remove(&chat_id);
        }
        chat_id == self.open_chat_id_i64()
    }

    /// What others are doing in the open chat (or topic) at `now`, e.g.
    /// `Ferris is typing…`.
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
                    .unwrap_or_else(|| "Someone".to_owned());
                let first = name.split_whitespace().next().unwrap_or(&name).to_owned();
                (first, a.kind)
            })
            .collect();
        let named = !matches!(
            self.chat_state(chat_id).map(|state| state.kind),
            Some(ChatKind::Private | ChatKind::Secret | ChatKind::Bot)
        );
        tgrs_core::model::activity_text(&names, named)
    }

    /// The open topic, to search or list its messages.
    pub fn open_message_topic(&self) -> Option<MessageTopic> {
        self.open_topic_id()
            .map(|forum_topic_id| MessageTopic::Forum(MessageTopicForum { forum_topic_id }))
    }

    /// The open topic, to send messages to: none for the General topic, where
    /// messages without a topic go.
    pub fn open_send_topic(&self) -> Option<MessageTopic> {
        self.open_topic()
            .filter(|topic| !topic.is_general)
            .and(self.open_message_topic())
    }

    /// Whether a message of the open chat in `topic` is shown: in a forum only
    /// the open topic's messages are.
    pub fn shows_message_topic(&self, topic: Option<&MessageTopic>) -> bool {
        self.shows_topic_id(topic_id_from_td(topic))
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
        topic: Option<&MessageTopic>,
        message: &MessageEntry,
    ) -> bool {
        let topic_id = topic_id_from_td(topic);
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
    pub fn set_open_chat_topic_info(&self, info: &ForumTopicInfo) -> bool {
        if info.chat_id != self.open_chat_id().as_i64() {
            return false;
        }
        let mut topics = self.open_chat_topics.lock().unwrap();
        match topics
            .iter_mut()
            .find(|t| t.topic_id == info.forum_topic_id)
        {
            Some(entry) => apply_topic_info(entry, info),
            None => {
                let top = topics.iter().map(|t| t.order).max().unwrap_or(0);
                let mut entry = TopicEntry {
                    chat_id: info.chat_id,
                    topic_id: info.forum_topic_id,
                    order: top + 1,
                    ..TopicEntry::default()
                };
                apply_topic_info(&mut entry, info);
                topics.push(entry);
                sort_topics(&mut topics);
            }
        }
        true
    }

    /// A topic of the open chat was read, pinned or muted.
    pub fn update_open_chat_topic(&self, update: &UpdateForumTopic) -> bool {
        if update.chat_id != self.open_chat_id().as_i64() {
            return false;
        }
        let mut topics = self.open_chat_topics.lock().unwrap();
        let Some(entry) = topics
            .iter_mut()
            .find(|t| t.topic_id == update.forum_topic_id)
        else {
            return false;
        };
        apply_topic_update(entry, update);
        // The update has no unread count, but it is zero once the last message is read
        let last_id = entry.last_message.as_ref().map_or(0, MessageEntry::id);
        if update.last_read_inbox_message_id >= last_id {
            entry.unread_count = 0;
        }
        sort_topics(&mut topics);
        true
    }

    /// Build the main chat list for the UI. Lock `chats` before `chats_index`: the TDLib update
    /// task takes `chats` then `chats_index` when applying position updates; the previous
    /// opposite order here could deadlock after a large catch-up when the UI rebuilt the list
    /// concurrently with incoming updates.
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

    /// The state of a chat that the chat actions toggle; None for an unknown chat.
    pub fn chat_state(&self, chat_id: i64) -> Option<ChatState> {
        let chats = self.chats();
        let chat = chats.get(&chat_id)?;
        let user = match &chat.r#type {
            ChatType::Private(p) => self.users().get(&p.user_id).cloned(),
            _ => None,
        };
        let position = |list: &ChatList| chat.positions.iter().find(|p| p.list == *list);
        let archived = position(&ChatList::Archive);
        let settings = &chat.notification_settings;
        Some(ChatState {
            chat_id,
            title: chat.title.clone(),
            kind: self.kind_of(chat, user.as_ref()),
            is_muted: !settings.use_default_mute_for && settings.mute_for > 0,
            is_archived: archived.is_some(),
            is_pinned: archived
                .or(position(&ChatList::Main))
                .is_some_and(|p| p.is_pinned),
            is_unread: chat.unread_count > 0 || chat.is_marked_as_unread,
            last_message_id: chat.last_message.as_ref().map_or(0, |m| m.id),
            is_blocked: chat.block_list == Some(BlockList::Main),
            can_clear_history: chat.can_be_deleted_only_for_self
                || chat.can_be_deleted_for_all_users,
            can_clear_history_for_everyone: chat.can_be_deleted_for_all_users,
        })
    }

    /// The other party of a private or secret chat, if known.
    pub fn chat_user(&self, chat_id: i64) -> Option<User> {
        let user_id = match self.chats().get(&chat_id).map(|chat| &chat.r#type) {
            Some(ChatType::Private(p)) => p.user_id,
            Some(ChatType::Secret(s)) => s.user_id,
            _ => return None,
        };
        self.users().get(&user_id).cloned()
    }

    /// Starts following a download of `media` for `purpose`, or follows it
    /// again as downloading when it's resumed or downloaded once more.
    pub fn start_transfer(&self, media: &Media, purpose: TransferPurpose) {
        let started = self.transfers_started.fetch_add(1, Ordering::Relaxed);
        let mut transfers = self.transfers.lock().unwrap();
        let transfer = transfers
            .entry(media.file.id)
            .or_insert_with(|| Transfer::new(media.clone(), purpose, started));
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

    /// Takes in TDLib's progress of a file; whether it's a followed download.
    /// A paused or cancelled download stays so, whatever TDLib reports.
    pub fn apply_file_update(&self, file: &tdlib_rs::types::File) -> bool {
        let mut transfers = self.transfers.lock().unwrap();
        let Some(transfer) = transfers.get_mut(&file.id) else {
            return false;
        };
        transfer.downloaded = file.local.downloaded_size;
        if file.size > 0 {
            transfer.size = file.size;
        } else if file.expected_size > 0 {
            transfer.size = file.expected_size;
        }
        if file.local.is_downloading_completed {
            transfer.state = TransferState::Done;
            transfer.media.file.local_path = file.local.path.clone();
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

    /// Your profile as the edit popup starts it: your name, the editable
    /// username and the bio, which is empty until your full info is loaded.
    /// None until TDLib has sent your user.
    pub fn my_profile_edit(&self) -> Option<ProfileEdit> {
        let me = self.me();
        let user = self.users().get(&me).cloned()?;
        let bio = self
            .users_full_info()
            .get(&me)
            .and_then(|full| full.bio.as_ref().map(|bio| bio.text.clone()))
            .unwrap_or_default();
        Some(ProfileEdit {
            first_name: user.first_name,
            last_name: user.last_name,
            bio,
            username: user
                .usernames
                .map(|u| u.editable_username)
                .unwrap_or_default(),
        })
    }

    /// Whether your full info (with the bio) has been loaded.
    pub fn my_full_info_loaded(&self) -> bool {
        self.users_full_info().contains_key(&self.me())
    }

    /// Whose full info the profile of `chat_id` shows; your own for your
    /// chat ID even before that chat is loaded. None for an unknown chat.
    pub fn profile_source(&self, chat_id: i64) -> Option<ProfileSource> {
        let me = self.me();
        let chats = self.chats();
        let Some(chat) = chats.get(&chat_id) else {
            return (me != 0 && chat_id == me).then_some(ProfileSource::User(me));
        };
        Some(match &chat.r#type {
            ChatType::Private(p) => ProfileSource::User(p.user_id),
            ChatType::Secret(s) => ProfileSource::User(s.user_id),
            ChatType::BasicGroup(g) => ProfileSource::BasicGroup(g.basic_group_id),
            ChatType::Supergroup(g) => ProfileSource::Supergroup(g.supergroup_id),
        })
    }

    /// The profile of a chat from what's cached; None for an unknown chat.
    /// The bio or description is there once the full info has been loaded.
    pub fn profile(&self, chat_id: i64) -> Option<Profile> {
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
                    let name = format!("{} {}", user.first_name, user.last_name);
                    if !name.trim().is_empty() {
                        profile.name = name.trim().to_owned();
                    }
                    profile.usernames = user
                        .usernames
                        .as_ref()
                        .map(|u| u.active_usernames.clone())
                        .unwrap_or_default();
                    profile.phone_number = user.phone_number.clone();
                    profile.status = match user.r#type {
                        UserType::Bot(_) => String::new(),
                        _ if profile.is_me => "online".to_owned(),
                        _ => user_status_text(&user.status),
                    };
                }
                if let Some(full) = self.users_full_info().get(&user_id) {
                    profile.is_loaded = true;
                    profile.bio = full
                        .bot_info
                        .as_ref()
                        .map(|bot| bot.description.clone())
                        .filter(|description| !description.is_empty())
                        .or_else(|| full.bio.as_ref().map(|bio| bio.text.clone()))
                        .unwrap_or_default();
                    profile.birthdate = full.birthdate.as_ref().map(birthdate_text);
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
                    profile.usernames = group
                        .usernames
                        .as_ref()
                        .map(|u| u.active_usernames.clone())
                        .unwrap_or_default();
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

    /// The text of the unsent message of a chat, or of a topic of the open
    /// chat (none for the General topic, whose draft is the chat's); empty if
    /// none.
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
                .map(|chat| draft_text(chat.draft_message.as_ref()))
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
                .unwrap_or_else(|| format!("User {uid}")),
            ForwardOrigin::HiddenUser(name) => {
                if name.trim().is_empty() {
                    "Hidden user".to_owned()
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
                    .unwrap_or_else(|| format!("Channel {chat_id}"));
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

    /// Returns a lightweight preview of members for a group/supergroup Info panel.
    /// Uses `BasicGroupFullInfo::members` when loaded, otherwise falls back to distinct
    /// recent message senders in the open chat.
    pub fn chat_members_preview(&self, chat_id: i64) -> Vec<MemberPreview> {
        let mut out = Vec::new();
        let mut seen = std::collections::HashSet::new();

        let basic_group_id = self.chats().get(&chat_id).and_then(|c| match &c.r#type {
            ChatType::BasicGroup(bg) => Some(bg.basic_group_id),
            _ => None,
        });

        if let Some(bg_id) = basic_group_id {
            let member_pairs: Vec<(i64, Option<String>)> = self
                .basic_groups_full_info()
                .get(&bg_id)
                .map(|info| {
                    info.members
                        .iter()
                        .filter_map(|m| {
                            let uid = match m.member_id {
                                tdlib_rs::enums::MessageSender::User(ref u) => u.user_id,
                                _ => return None,
                            };
                            let role = match m.status {
                                tdlib_rs::enums::ChatMemberStatus::Creator(_) => {
                                    Some("owner".to_owned())
                                }
                                tdlib_rs::enums::ChatMemberStatus::Administrator(_) => {
                                    Some("admin".to_owned())
                                }
                                _ => None,
                            };
                            Some((uid, role))
                        })
                        .collect()
                })
                .unwrap_or_default();

            let users = self.users();
            for (uid, role) in member_pairs.into_iter().take(24) {
                if !seen.insert(uid) {
                    continue;
                }
                if let Some(u) = users.get(&uid) {
                    let name = format!("{} {}", u.first_name, u.last_name)
                        .trim()
                        .to_owned();
                    let is_online = matches!(u.status, UserStatus::Online(_));
                    let status = if is_online {
                        "online".to_owned()
                    } else {
                        user_status_text(&u.status)
                    };
                    out.push(MemberPreview {
                        user_id: uid,
                        name: if name.is_empty() {
                            format!("User {uid}")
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
                    let name = format!("{} {}", u.first_name, u.last_name)
                        .trim()
                        .to_owned();
                    let is_online = matches!(u.status, UserStatus::Online(_));
                    let status = if is_online {
                        "online".to_owned()
                    } else {
                        user_status_text(&u.status)
                    };
                    out.push(MemberPreview {
                        user_id: uid,
                        name: if name.is_empty() {
                            format!("User {uid}")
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

    /// The row standing for the archive at the top of the main chat list: the
    /// newest archived message, the archived chats' names as its preview and
    /// how many of them are unread. None while no chat is archived.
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
            chat_name: ARCHIVE_NAME.to_owned(),
            kind: ChatKind::Archive,
            last_message: archived
                .iter()
                .filter_map(|chat| chat.last_message.as_ref())
                .max_by_key(|message| message.timestamp())
                .cloned(),
            summary: Some(names.join(", ")),
            unread_count: i32::try_from(unread.len()).unwrap_or(i32::MAX),
            unread_mention_count: archived.iter().map(|chat| chat.unread_mention_count).sum(),
            // Dimmed unless an unmuted chat is unread
            is_muted: unread.iter().all(|chat| chat.is_muted),
            ..ChatListEntry::default()
        })
    }

    /// The rows of the chats in `index`, in its order.
    fn entries_of(
        &self,
        chats: &HashMap<i64, Chat>,
        index: &BTreeSet<OrderedChat>,
    ) -> Vec<ChatListEntry> {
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
                entry.last_message = chat.last_message.as_ref().map(message_entry_from_td);
                entry.unread_mention_count = chat.unread_mention_count;
                entry.draft = draft_text(chat.draft_message.as_ref());
                let settings = &chat.notification_settings;
                entry.is_muted = !settings.use_default_mute_for && settings.mute_for > 0;
                let private_user = if let ChatType::Private(p) = &chat.r#type {
                    entry.user_id = Some(p.user_id);
                    self.users().get(&p.user_id).cloned()
                } else {
                    None
                };
                entry.is_online = private_user
                    .as_ref()
                    .is_some_and(|u| matches!(u.status, UserStatus::Online(_)));
                entry.kind = self.kind_of(chat, private_user.as_ref());
                entry.photo = chat.photo.as_ref().map(|p| media_file_from_td(&p.small));
            }
            chat_list.push(entry);
        }
        chat_list
    }
}

impl Default for Store {
    fn default() -> Self {
        Self {
            transfers: Mutex::default(),
            transfers_started: AtomicU64::new(0),
            send_silently: AtomicBool::new(false),
            activities: Mutex::default(),
            users: Mutex::default(),
            basic_groups: Mutex::default(),
            supergroups: Mutex::default(),
            secret_chats: Mutex::default(),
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
            open_chat_user: Mutex::default(),
            open_chat_is_forum: AtomicBool::new(false),
            open_chat_topics: Mutex::default(),
            open_topic_id: AtomicI32::new(0),
            last_acknowledged_message_id: AtomicI64::new(0),
            from_message_id: AtomicI64::new(0),
            history_loading: AtomicBool::new(false),
            jump_target_message_id: AtomicMessageId::new(MessageId::NONE),
            reply_message_id: AtomicMessageId::new(MessageId::NONE),
            reply_message_text: Mutex::default(),
        }
    }
}

/// Pinned topics first, then the highest order, like TDLib's topic list.
fn sort_topics(topics: &mut [TopicEntry]) {
    topics.sort_by_key(|topic| {
        (
            std::cmp::Reverse(topic.is_pinned),
            std::cmp::Reverse(topic.order),
        )
    });
}
