use super::message::MessageEntry;

/// Backend-neutral reference to a message's topic inside a chat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MessageTopicRef {
    /// A forum topic identified by its topic id.
    Forum(i32),
}

impl MessageTopicRef {
    /// The forum topic id, when this is a forum topic.
    pub fn forum_topic_id(self) -> i32 {
        match self {
            Self::Forum(id) => id,
        }
    }
}

/// Metadata update for a forum topic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicInfoUpdate {
    /// Forum chat id.
    pub chat_id: i64,
    /// Forum topic id.
    pub topic_id: i32,
    /// Topic title.
    pub name: String,
    /// Whether this is the General topic.
    pub is_general: bool,
    /// Whether the topic is closed.
    pub is_closed: bool,
    /// Whether the topic is hidden.
    pub is_hidden: bool,
}

/// State update for a forum topic (pin, read state, mute, draft).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopicStateUpdate {
    /// Forum chat id.
    pub chat_id: i64,
    /// Forum topic id.
    pub topic_id: i32,
    /// Whether the topic is pinned.
    pub is_pinned: bool,
    /// Unread mentions count.
    pub unread_mention_count: i32,
    /// Last read incoming message id.
    pub last_read_inbox_message_id: i64,
    /// Last read outgoing message id.
    pub last_read_outbox_message_id: i64,
    /// Notifications muted.
    pub is_muted: bool,
    /// Draft message text.
    pub draft: String,
}

/// One row of a forum's topic list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TopicEntry {
    /// The forum.
    pub chat_id: i64,
    /// The topic.
    pub topic_id: i32,
    /// Its name.
    pub name: String,
    /// Orders the topic list, the highest first.
    pub order: i64,
    /// The newest message, if loaded.
    pub last_message: Option<MessageEntry>,
    /// Whether this topic is pinned in the topic list.
    pub is_pinned: bool,
    /// The General topic, where messages without a topic go.
    pub is_general: bool,
    /// Only admins and the topic's creator can write in a closed topic.
    pub is_closed: bool,
    /// The General topic can be hidden above the topic list.
    pub is_hidden: bool,
    /// Unread messages.
    pub unread_count: i32,
    /// Unread messages that mention you.
    pub unread_mention_count: i32,
    /// Identifier of the last read incoming message.
    pub last_read_inbox_message_id: i64,
    /// Identifier of the last read outgoing message.
    pub last_read_outbox_message_id: i64,
    /// Notifications are turned off.
    pub is_muted: bool,
    /// The text of an unsent message; empty if none.
    pub draft: String,
}

impl TopicEntry {
    /// The icon shown before the topic's name.
    pub fn icon(&self) -> &'static str {
        if self.is_general { "#" } else { "💬" }
    }

    /// Whether `topic_id` (a message's forum topic id) matches this topic.
    /// Messages of the General topic may arrive with `None`.
    pub fn contains_topic_id(&self, topic_id: Option<i32>) -> bool {
        match topic_id {
            Some(id) => id == self.topic_id,
            None => self.is_general,
        }
    }
}
