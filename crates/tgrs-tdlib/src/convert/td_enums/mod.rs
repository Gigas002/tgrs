//! Conversions between TDLib enums/reply types and [`tgrs_core::model::td_enums`].

use tdlib_rs::{
    enums::{ChatList, MessageSender},
    types::{
        ChatListFolder, InputMessageReplyToMessage, MessageReplyToMessage, MessageReplyToStory,
        MessageSenderChat, MessageSenderUser,
    },
};
use tgrs_core::model::{
    TdChatList, TdMessageReplyToMessage, TdMessageReplyToStory, TdMessageSender,
};

/// Converts a domain reply target into TDLib's [`InputMessageReplyToMessage`].
pub fn reply_to_message_to_input_td(
    reply_to_message: &TdMessageReplyToMessage,
) -> InputMessageReplyToMessage {
    InputMessageReplyToMessage {
        message_id: reply_to_message.message_id,
        quote: reply_to_message
            .quote
            .as_ref()
            .filter(|q| !q.is_empty())
            .map(|q| tdlib_rs::types::InputTextQuote {
                text: tdlib_rs::types::FormattedText {
                    text: q.clone(),
                    entities: Vec::new(),
                },
                position: 0,
                ..Default::default()
            }),
        checklist_task_id: 0,
        poll_option_id: String::new(),
    }
}

/// Converts TDLib's [`MessageReplyToMessage`] into [`TdMessageReplyToMessage`].
pub fn reply_to_message_from_td(
    reply_to_message: &MessageReplyToMessage,
) -> TdMessageReplyToMessage {
    TdMessageReplyToMessage {
        chat_id: reply_to_message.chat_id,
        message_id: reply_to_message.message_id,
        quote: reply_to_message
            .quote
            .as_ref()
            .map(|q| q.text.text.clone())
            .filter(|s| !s.is_empty()),
    }
}

/// Converts a domain story reply into TDLib's [`MessageReplyToStory`].
pub fn reply_to_story_to_td(reply_to_story: &TdMessageReplyToStory) -> MessageReplyToStory {
    MessageReplyToStory {
        story_poster_chat_id: reply_to_story.story_sender_chat_id,
        story_id: reply_to_story.story_id,
    }
}

/// Converts TDLib's [`MessageReplyToStory`] into [`TdMessageReplyToStory`].
pub fn reply_to_story_from_td(reply_to_story: &MessageReplyToStory) -> TdMessageReplyToStory {
    TdMessageReplyToStory {
        story_sender_chat_id: reply_to_story.story_poster_chat_id,
        story_id: reply_to_story.story_id,
    }
}

/// Converts TDLib's [`ChatList`] into [`TdChatList`].
pub fn chat_list_from_td(chat_list: ChatList) -> TdChatList {
    match chat_list {
        ChatList::Main => TdChatList::Main,
        ChatList::Archive => TdChatList::Archive,
        ChatList::Folder(folder_id) => TdChatList::Folder(folder_id.chat_folder_id),
    }
}

/// Converts [`TdChatList`] into TDLib's [`ChatList`].
pub fn chat_list_to_td(td_chat_list: TdChatList) -> ChatList {
    match td_chat_list {
        TdChatList::Main => ChatList::Main,
        TdChatList::Archive => ChatList::Archive,
        TdChatList::Folder(folder_id) => ChatList::Folder(ChatListFolder {
            chat_folder_id: folder_id,
        }),
    }
}

/// Converts TDLib's [`MessageSender`] into [`TdMessageSender`].
pub fn message_sender_from_td(sender: &MessageSender) -> TdMessageSender {
    match sender {
        MessageSender::User(user) => TdMessageSender::User(user.user_id),
        MessageSender::Chat(chat) => TdMessageSender::Chat(chat.chat_id),
    }
}

/// Converts [`TdMessageSender`] into TDLib's [`MessageSender`].
pub fn message_sender_to_td(sender: TdMessageSender) -> MessageSender {
    match sender {
        TdMessageSender::User(user_id) => MessageSender::User(MessageSenderUser { user_id }),
        TdMessageSender::Chat(chat_id) => MessageSender::Chat(MessageSenderChat { chat_id }),
    }
}
