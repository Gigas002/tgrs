use std::hash::Hash;

/// Who sent a message: a user or a chat.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TdMessageSender {
    /// A user.
    User(i64),
    /// A chat (a channel, or a group posting as itself).
    Chat(i64),
}

/// A chat list.
#[derive(Debug, Copy, Clone, Eq, PartialEq, Hash)]
pub enum TdChatList {
    /// The main list.
    Main,
    /// The archive.
    Archive,
    /// A chat folder.
    Folder(i32),
}

/// What a message replies to.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub enum TdMessageReplyTo {
    /// A message.
    Message(TdMessageReplyToMessage),
    /// A story.
    Story(TdMessageReplyToStory),
}

/// A reply to a message.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct TdMessageReplyToMessage {
    /// The identifier of the chat to which the replied message belongs; ignored for outgoing replies.
    pub chat_id: i64,
    /// The identifier of the replied message.
    pub message_id: i64,
    /// Quoted excerpt of the replied-to message, if the sender selected a quote.
    pub quote: Option<String>,
}

/// A reply to a story.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct TdMessageReplyToStory {
    /// The identifier of the sender of the replied story.
    pub story_sender_chat_id: i64,
    /// The identifier of the replied story.
    pub story_id: i32,
}
