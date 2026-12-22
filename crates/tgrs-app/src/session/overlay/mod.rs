//! The drawer, dialog or menu shown over the main view; one at a time. Each frontend draws
//! them its own way (a side drawer, a cursor menu, a terminal popup); the state is shared.

use tgrs_core::model::{
    BlockedSender, GlobalSearchHit, MessageEntry, NotificationSettings, PrivacySettings,
    ProfileEdit, ProfileField, SessionEntry, SharedMediaFilter, StorageUsage,
};

/// What is shown over the main view.
#[derive(Debug, Clone, Default, PartialEq)]
pub enum Overlay {
    /// Nothing.
    #[default]
    None,
    /// The main menu.
    MainMenu,
    /// Pick the chat to forward messages to.
    ForwardPicker {
        /// The chat the messages are in.
        from_chat_id: i64,
        /// The messages.
        message_ids: Vec<i64>,
        /// The search text over the chats.
        filter: String,
        /// Forward as a copy, without the original author.
        send_copy: bool,
    },
    /// Pick a reaction for a message.
    ReactionPicker {
        /// The chat.
        chat_id: i64,
        /// The message.
        message_id: i64,
        /// The reactions the chat allows.
        emojis: Vec<String>,
    },
    /// Send the picked images as compressed photos or as files, with a caption.
    SendAsPrompt {
        /// The files.
        paths: Vec<String>,
        /// The caption.
        caption: String,
    },
    /// Search the open chat.
    SearchMessages {
        /// The search text.
        query: String,
        /// What matched.
        results: Vec<MessageEntry>,
    },
    /// Search every chat.
    GlobalSearch {
        /// The search text.
        query: String,
        /// What matched.
        results: Vec<GlobalSearchHit>,
    },
    /// The open chat's pinned messages.
    PinnedMessages {
        /// The messages.
        messages: Vec<MessageEntry>,
    },
    /// The open forum's topics.
    Topics,
    /// A chat's or person's profile with its shared media.
    Profile {
        /// The chat.
        chat_id: i64,
        /// The shared-media tab.
        tab: SharedMediaFilter,
        /// The tab's messages.
        items: Vec<MessageEntry>,
        /// The tab is loading.
        loading: bool,
    },
    /// Edit the user's own profile.
    EditProfile {
        /// The profile as it was opened.
        original: ProfileEdit,
        /// The profile as edited.
        draft: ProfileEdit,
        /// The field being edited.
        field: ProfileField,
    },
    /// The account's active sessions.
    Sessions {
        /// The sessions.
        sessions: Vec<SessionEntry>,
    },
    /// Storage use and clearing the cache.
    Storage {
        /// The usage, once loaded.
        usage: Option<StorageUsage>,
    },
    /// Downloads and uploads.
    Downloads,
    /// Blocked people and chats.
    BlockedList {
        /// The list.
        blocked: Vec<BlockedSender>,
    },
    /// Privacy settings.
    PrivacySettings {
        /// The settings, once loaded.
        settings: Option<PrivacySettings>,
    },
    /// Notification settings.
    NotificationSettings {
        /// The settings, once loaded.
        settings: Option<NotificationSettings>,
    },
    /// Report a chat or a message.
    Report {
        /// The chat.
        chat_id: i64,
        /// The message, if one.
        message_id: Option<i64>,
        /// The comment.
        comment: String,
    },
    /// Open a chat by `@username`.
    FindChat {
        /// The username typed.
        query: String,
    },
    /// Keyboard shortcuts and commands.
    CommandGuide,
}

impl Overlay {
    /// Nothing is shown.
    pub fn is_none(&self) -> bool {
        matches!(self, Self::None)
    }

    /// The text of the overlay's input box, if it has one.
    pub fn input(&self) -> Option<&str> {
        match self {
            Self::ForwardPicker { filter, .. } => Some(filter),
            Self::SendAsPrompt { caption, .. } => Some(caption),
            Self::SearchMessages { query, .. }
            | Self::GlobalSearch { query, .. }
            | Self::FindChat { query } => Some(query),
            Self::Report { comment, .. } => Some(comment),
            Self::EditProfile { draft, field, .. } => Some(draft.get(*field)),
            _ => None,
        }
    }

    /// Sets the text of the overlay's input box; `false` when it has none.
    pub fn set_input(&mut self, text: String) -> bool {
        match self {
            Self::ForwardPicker { filter: s, .. }
            | Self::SendAsPrompt { caption: s, .. }
            | Self::SearchMessages { query: s, .. }
            | Self::GlobalSearch { query: s, .. }
            | Self::FindChat { query: s }
            | Self::Report { comment: s, .. } => *s = text,
            Self::EditProfile { draft, field, .. } => draft.set(*field, text),
            _ => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests;
