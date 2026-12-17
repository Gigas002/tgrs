use super::message::MessageEntry;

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
