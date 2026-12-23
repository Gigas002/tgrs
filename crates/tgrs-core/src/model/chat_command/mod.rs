//! What can be done with a chat, how it's worded, and when it's allowed.

use super::chat::{ChatKind, ChatState};
use tgrs_i18n::t;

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
            Self::ToggleMute if state.is_muted => t!("chat-command-unmute"),
            Self::ToggleMute => t!("chat-command-mute"),
            Self::ToggleArchive if state.is_archived => t!("chat-command-unarchive"),
            Self::ToggleArchive => t!("chat-command-archive"),
            Self::TogglePin if state.is_pinned => t!("chat-command-unpin-chat"),
            Self::TogglePin => t!("chat-command-pin-chat"),
            Self::ToggleRead if state.is_unread => t!("chat-command-mark-as-read"),
            Self::ToggleRead => t!("chat-command-mark-as-unread"),
            Self::ToggleBlock if state.is_blocked => t!("chat-command-unblock"),
            Self::ToggleBlock => t!("chat-command-block"),
            Self::Report => t!("chat-command-report"),
            Self::ClearHistory => t!("chat-command-clear-history"),
            Self::ClearHistoryForEveryone => t!("chat-command-clear-history-for-everyone"),
            Self::Remove => match state.kind {
                ChatKind::Channel => t!("chat-command-leave-channel"),
                ChatKind::Group => t!("chat-command-leave-group"),
                _ => t!("chat-command-delete-chat"),
            },
        }
    }

    /// What happened to a chat that was in `state` once it ran, e.g. `unmuted`.
    pub fn done_label(self, state: &ChatState) -> &'static str {
        match self {
            Self::ToggleMute if state.is_muted => t!("chat-command-unmuted"),
            Self::ToggleMute => t!("chat-command-muted"),
            Self::ToggleArchive if state.is_archived => t!("chat-command-unarchived"),
            Self::ToggleArchive => t!("chat-command-archived"),
            Self::TogglePin if state.is_pinned => t!("chat-command-unpinned"),
            Self::TogglePin => t!("chat-command-pinned"),
            Self::ToggleRead if state.is_unread => t!("chat-command-marked-as-read"),
            Self::ToggleRead => t!("chat-command-marked-as-unread"),
            Self::ToggleBlock if state.is_blocked => t!("chat-command-unblocked"),
            Self::ToggleBlock => t!("chat-command-blocked"),
            Self::Report => t!("chat-command-reported"),
            Self::ClearHistory => t!("chat-command-history-cleared"),
            Self::ClearHistoryForEveryone => t!("chat-command-history-cleared-for-everyone"),
            Self::Remove if state.is_left() => t!("chat-command-left"),
            Self::Remove => t!("chat-command-deleted"),
        }
    }

    /// Why it doesn't apply to a chat in `state`, if it doesn't.
    pub fn unavailable(self, state: &ChatState) -> Option<&'static str> {
        match self {
            Self::ToggleArchive | Self::Report if state.kind == ChatKind::Saved => {
                Some(t!("chat-command-saved-messages"))
            }
            Self::ToggleBlock if !state.is_blockable() => Some(t!("chat-command-not-a-person")),
            Self::ClearHistory if !state.can_clear_history => {
                Some(t!("chat-command-not-allowed-here"))
            }
            Self::ClearHistoryForEveryone if !state.can_clear_history_for_everyone => {
                Some(if state.can_clear_history {
                    t!("chat-command-only-for-you-here")
                } else {
                    t!("chat-command-not-allowed-here")
                })
            }
            _ => None,
        }
    }
}
