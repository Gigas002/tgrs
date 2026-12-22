//! What can be done with a chat, how it's worded, and when it's allowed.

use super::chat::{ChatKind, ChatState};

#[cfg(test)]
mod tests;

/// Something to do with a chat, from a key or a menu.
#[derive(Debug, Clone, Copy, Eq, PartialEq, Hash)]
pub enum ChatCommand {
    /// Turn notifications off, or back on.
    ToggleMute,
    /// Move the chat to the archive, or back to the main chat list.
    ToggleArchive,
    /// Pin the chat at the top of its chat list, or unpin it.
    TogglePin,
    /// Mark the chat as read, or as unread.
    ToggleRead,
    /// Leave a group or channel, delete any other chat; asks to confirm.
    Remove,
    /// Block the person or bot of a private chat, or unblock them.
    ToggleBlock,
    /// Report the chat to Telegram's moderators.
    Report,
    /// Delete every message for you, keeping the chat; asks to confirm.
    ClearHistory,
    /// Delete every message for everyone in the chat; asks to confirm.
    ClearHistoryForEveryone,
}

impl ChatCommand {
    /// Every command, in the order of the chat menu.
    pub const ALL: [Self; 9] = [
        Self::ToggleMute,
        Self::ToggleArchive,
        Self::TogglePin,
        Self::ToggleRead,
        Self::ToggleBlock,
        Self::Report,
        Self::ClearHistory,
        Self::ClearHistoryForEveryone,
        Self::Remove,
    ];

    /// Whether it runs only once confirmed: it can't be undone.
    pub fn needs_confirmation(self) -> bool {
        matches!(
            self,
            Self::Remove | Self::ClearHistory | Self::ClearHistoryForEveryone
        )
    }

    /// What it does to a chat in `state`, e.g. `unmute`.
    pub fn label(self, state: &ChatState) -> &'static str {
        match self {
            Self::ToggleMute if state.is_muted => "unmute",
            Self::ToggleMute => "mute",
            Self::ToggleArchive if state.is_archived => "unarchive",
            Self::ToggleArchive => "archive",
            Self::TogglePin if state.is_pinned => "unpin chat",
            Self::TogglePin => "pin chat",
            Self::ToggleRead if state.is_unread => "mark as read",
            Self::ToggleRead => "mark as unread",
            Self::ToggleBlock if state.is_blocked => "unblock",
            Self::ToggleBlock => "block",
            Self::Report => "report",
            Self::ClearHistory => "clear history",
            Self::ClearHistoryForEveryone => "clear history for everyone",
            Self::Remove => match state.kind {
                ChatKind::Channel => "leave channel",
                ChatKind::Group => "leave group",
                _ => "delete chat",
            },
        }
    }

    /// What happened to a chat that was in `state` once it ran, e.g. `unmuted`.
    pub fn done_label(self, state: &ChatState) -> &'static str {
        match self {
            Self::ToggleMute if state.is_muted => "unmuted",
            Self::ToggleMute => "muted",
            Self::ToggleArchive if state.is_archived => "unarchived",
            Self::ToggleArchive => "archived",
            Self::TogglePin if state.is_pinned => "unpinned",
            Self::TogglePin => "pinned",
            Self::ToggleRead if state.is_unread => "marked as read",
            Self::ToggleRead => "marked as unread",
            Self::ToggleBlock if state.is_blocked => "unblocked",
            Self::ToggleBlock => "blocked",
            Self::Report => "reported",
            Self::ClearHistory => "history cleared",
            Self::ClearHistoryForEveryone => "history cleared for everyone",
            Self::Remove if state.is_left() => "left",
            Self::Remove => "deleted",
        }
    }

    /// Why it doesn't apply to a chat in `state`, if it doesn't.
    pub fn unavailable(self, state: &ChatState) -> Option<&'static str> {
        match self {
            Self::ToggleArchive | Self::Report if state.kind == ChatKind::Saved => {
                Some("saved messages")
            }
            Self::ToggleBlock if !state.is_blockable() => Some("not a person"),
            Self::ClearHistory if !state.can_clear_history => Some("not allowed here"),
            Self::ClearHistoryForEveryone if !state.can_clear_history_for_everyone => {
                Some(if state.can_clear_history {
                    "only for you here"
                } else {
                    "not allowed here"
                })
            }
            _ => None,
        }
    }
}
