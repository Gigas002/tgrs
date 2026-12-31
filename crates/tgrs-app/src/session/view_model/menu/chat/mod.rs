//! The menu of a chat.

use tgrs_assets::Icon;
#[cfg(feature = "timed-ttl")]
use tgrs_core::model::MuteDuration;
use tgrs_core::model::{ChatCommand, ChatKind, ChatState};
use tgrs_i18n::t;

use super::{MenuItem, MenuVm, capitalized, danger, item, listed};
#[cfg(feature = "timed-ttl")]
use crate::theme::menus::Mute;
use crate::{
    session::{Action, ChatOp, Session},
    theme::menus::{
        Words,
        items::{ChatItem, List},
    },
};

/// For how long a chat can be without sound.
#[cfg(feature = "timed-ttl")]
fn mute_menu(chat_id: i64) -> Vec<MenuItem> {
    let durations = MuteDuration::ALL.into_iter();
    let durations = durations.filter(|duration| *duration != MuteDuration::Unmute);
    let entry = |duration: MuteDuration| {
        let icon = match duration {
            MuteDuration::Forever => Icon::BellOff,
            _ => Icon::MuteFor,
        };
        let mute = Action::Chat(ChatOp::MuteFor(duration), chat_id);
        item(Some(icon), duration.label(), mute)
    };
    durations.map(entry).collect()
}

/// The icon of what `command` does to a chat in `state`.
pub(in crate::session::view_model) fn chat_command_icon(
    command: ChatCommand,
    state: &ChatState,
) -> Icon {
    match command {
        ChatCommand::ToggleMute if state.is_muted => Icon::Bell,
        ChatCommand::ToggleMute => Icon::BellOff,
        ChatCommand::TogglePin if state.is_pinned => Icon::Unpin,
        ChatCommand::TogglePin => Icon::Pin,
        ChatCommand::ToggleArchive => Icon::Archive,
        ChatCommand::ToggleRead if state.is_unread => Icon::Read,
        ChatCommand::ToggleRead => Icon::Unread,
        ChatCommand::ToggleBlock => Icon::Block,
        ChatCommand::Remove if matches!(state.kind, ChatKind::Channel | ChatKind::Group) => {
            Icon::Leave
        }
        ChatCommand::Remove => Icon::Delete,
        ChatCommand::ClearHistory | ChatCommand::ClearHistoryForEveryone => Icon::Clear,
        ChatCommand::Report => Icon::Report,
    }
}

/// The command an entry gives, if it gives one.
const fn command(item: ChatItem) -> Option<ChatCommand> {
    Some(match item {
        ChatItem::Mute => ChatCommand::ToggleMute,
        ChatItem::Archive => ChatCommand::ToggleArchive,
        ChatItem::Pin => ChatCommand::TogglePin,
        ChatItem::Read => ChatCommand::ToggleRead,
        ChatItem::Block => ChatCommand::ToggleBlock,
        ChatItem::Report => ChatCommand::Report,
        ChatItem::ClearHistory => ChatCommand::ClearHistory,
        ChatItem::ClearHistoryForEveryone => ChatCommand::ClearHistoryForEveryone,
        ChatItem::Remove => ChatCommand::Remove,
        ChatItem::Profile | ChatItem::MuteFor | ChatItem::AutoDelete | ChatItem::MovePinned => {
            return None;
        }
    })
}

/// What Telegram Desktop says for `command`, where it says it otherwise.
fn telegram_words(command: ChatCommand, state: &ChatState) -> Option<&'static str> {
    Some(match command {
        ChatCommand::TogglePin if state.is_pinned => t!("menu-unpin"),
        ChatCommand::TogglePin => t!("menu-pin"),
        ChatCommand::ToggleBlock if state.is_blocked => t!("menu-telegram-unblock"),
        ChatCommand::ToggleBlock if state.kind == ChatKind::Bot => t!("menu-telegram-block-bot"),
        ChatCommand::ToggleBlock => t!("menu-telegram-block"),
        _ => return None,
    })
}

impl Session {
    /// The menu of a chat with what `list` names.
    pub(super) fn chat_menu_vm(&self, chat_id: i64, list: &List<ChatItem>) -> MenuVm {
        let state = self.store.chat_state(chat_id).unwrap_or_default();
        MenuVm {
            reactions: Vec::new(),
            more_reactions: None,
            items: listed(list, |entry, items| {
                self.chat_items(chat_id, &state, entry, items);
            }),
        }
    }

    /// Puts what `entry` stands for into `items`: nothing where it has nothing to do.
    fn chat_items(
        &self,
        chat_id: i64,
        state: &ChatState,
        entry: ChatItem,
        items: &mut Vec<MenuItem>,
    ) {
        let op = |op: ChatOp| Action::Chat(op, chat_id);
        match entry {
            ChatItem::Profile if chat_id != 0 => {
                let telegram = match state.kind {
                    ChatKind::Group => t!("menu-telegram-view-group"),
                    ChatKind::Channel => t!("menu-telegram-view-channel"),
                    _ => t!("menu-view-profile"),
                };
                let label = self.words(t!("menu-view-profile"), telegram);
                items.push(item(Some(Icon::About), label, op(ChatOp::Profile)));
            }
            #[cfg(feature = "timed-ttl")]
            ChatItem::MuteFor if chat_id != 0 && self.config.menus.mute == Mute::Apart => {
                let mute = op(ChatOp::TimedMute);
                items.push(item(Some(Icon::MuteFor), t!("menu-mute-for"), mute));
            }
            #[cfg(feature = "timed-ttl")]
            ChatItem::AutoDelete if chat_id != 0 => {
                let timer = op(ChatOp::AutoDelete);
                items.push(item(Some(Icon::Timer), t!("menu-auto-delete"), timer));
            }
            ChatItem::MovePinned if state.is_pinned => items.extend([
                item(
                    Some(Icon::MoveUp),
                    t!("menu-move-pinned-up"),
                    op(ChatOp::MovePin(true)),
                ),
                item(
                    Some(Icon::MoveDown),
                    t!("menu-move-pinned-down"),
                    op(ChatOp::MovePin(false)),
                ),
            ]),
            _ => {
                let command = command(entry).filter(|c| c.unavailable(state).is_none());
                items.extend(command.map(|command| self.command_item(chat_id, state, command)));
            }
        }
    }

    /// The entry that gives a chat in `state` a `command`.
    fn command_item(&self, chat_id: i64, state: &ChatState, command: ChatCommand) -> MenuItem {
        let action = Self::chat_command(chat_id, command);
        let icon = Some(chat_command_icon(command, state));
        #[cfg(feature = "timed-ttl")]
        if command == ChatCommand::ToggleMute
            && !state.is_muted
            && self.config.menus.mute == Mute::Together
        {
            return MenuItem {
                submenu: mute_menu(chat_id),
                ..item(icon, t!("menu-mute-notifications"), action)
            };
        }
        let telegram = telegram_words(command, state);
        let telegram = telegram.filter(|_| self.config.menus.words == Words::Telegram);
        let label = telegram.map_or_else(|| capitalized(command.label(state)), str::to_owned);
        match &action {
            Action::Confirm { key, .. } if self.is_armed(key) => {
                let label = t!("menu-once-more-to-confirm", label = command.label(state));
                MenuItem {
                    armed: true,
                    ..danger(icon, label, action)
                }
            }
            Action::Confirm { .. } => danger(icon, label, action),
            _ => item(icon, label, action),
        }
    }
}
