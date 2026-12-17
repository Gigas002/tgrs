use std::hash::Hash;

use tdlib_rs::{
    enums::{ChatList, MessageSender},
    types::{ChatListFolder, MessageSenderChat, MessageSenderUser},
};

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
    /// The identifier of the chat to which the replied message belongs; ignored for outgoing replies. For example, messages in the Replies chat are replies to messages in different chats
    pub chat_id: i64,
    /// The identifier of the replied message
    pub message_id: i64,
}

impl From<&TdMessageReplyToMessage> for tdlib_rs::types::InputMessageReplyToMessage {
    fn from(reply_to_message: &TdMessageReplyToMessage) -> Self {
        tdlib_rs::types::InputMessageReplyToMessage {
            message_id: reply_to_message.message_id,
            quote: None,
            checklist_task_id: 0,
            poll_option_id: String::new(),
        }
    }
}

impl From<&tdlib_rs::types::MessageReplyToMessage> for TdMessageReplyToMessage {
    fn from(reply_to_message: &tdlib_rs::types::MessageReplyToMessage) -> Self {
        TdMessageReplyToMessage {
            chat_id: reply_to_message.chat_id,
            message_id: reply_to_message.message_id,
        }
    }
}

/// A reply to a story.
#[derive(Debug, Clone, Eq, PartialEq, Hash)]
pub struct TdMessageReplyToStory {
    /// The identifier of the sender of the replied story. Currently, stories can be replied only in the sender's chat
    pub story_sender_chat_id: i64,
    /// The identifier of the replied story
    pub story_id: i32,
}

impl From<&TdMessageReplyToStory> for tdlib_rs::types::MessageReplyToStory {
    fn from(reply_to_story: &TdMessageReplyToStory) -> Self {
        tdlib_rs::types::MessageReplyToStory {
            story_poster_chat_id: reply_to_story.story_sender_chat_id,
            story_id: reply_to_story.story_id,
        }
    }
}

impl From<&tdlib_rs::types::MessageReplyToStory> for TdMessageReplyToStory {
    fn from(reply_to_story: &tdlib_rs::types::MessageReplyToStory) -> Self {
        TdMessageReplyToStory {
            story_sender_chat_id: reply_to_story.story_poster_chat_id,
            story_id: reply_to_story.story_id,
        }
    }
}

impl From<ChatList> for TdChatList {
    fn from(chat_list: ChatList) -> Self {
        match chat_list {
            ChatList::Main => TdChatList::Main,
            ChatList::Archive => TdChatList::Archive,
            ChatList::Folder(folder_id) => TdChatList::Folder(folder_id.chat_folder_id),
        }
    }
}

impl From<TdChatList> for ChatList {
    fn from(td_chat_list: TdChatList) -> Self {
        match td_chat_list {
            TdChatList::Main => ChatList::Main,
            TdChatList::Archive => ChatList::Archive,
            TdChatList::Folder(folder_id) => ChatList::Folder(ChatListFolder {
                chat_folder_id: folder_id,
            }),
        }
    }
}

impl From<&MessageSender> for TdMessageSender {
    fn from(sender: &MessageSender) -> Self {
        match sender {
            MessageSender::User(user) => Self::User(user.user_id),
            MessageSender::Chat(chat) => Self::Chat(chat.chat_id),
        }
    }
}

impl From<TdMessageSender> for MessageSender {
    fn from(sender: TdMessageSender) -> Self {
        match sender {
            TdMessageSender::User(user_id) => Self::User(MessageSenderUser { user_id }),
            TdMessageSender::Chat(chat_id) => Self::Chat(MessageSenderChat { chat_id }),
        }
    }
}
