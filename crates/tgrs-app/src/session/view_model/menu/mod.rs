//! The menu opened on a chat, a message, or the send button: a right-click menu in a GUI,
//! a popup in the TUI.

use tgrs_assets::Icon;
use tgrs_core::model::{ChatCommand, ChatKind, ChatState, MessageEntry};
use tgrs_i18n::t;

#[cfg(feature = "timed-ttl")]
use crate::theme::menus::Mute;
#[cfg(feature = "timed-ttl")]
use tgrs_core::model::MuteDuration;

use crate::{
    session::{Action, ChatOp, Menu, MessageOp, Session, text_selection::TextSelection},
    theme::{icons::shared, menus::Reactions},
};

/// Reactions offered at the top of a message's menu.
pub const QUICK_REACTIONS: [&str; 5] = ["👍", "❤️", "🔥", "🎉", "😂"];

/// Those over it: the first ones of Telegram's.
const STRIP_REACTIONS: [&str; 7] = ["👍", "👎", "❤️", "🔥", "🥰", "👏", "😁"];

/// An entry of the menu.
#[derive(Debug, Clone)]
pub struct MenuItem {
    /// Leading SVG icon, if any.
    pub icon: Option<Icon>,
    /// What it says.
    pub label: String,
    /// It deletes or leaves (drawn in the danger colour).
    pub danger: bool,
    /// It waits for the click that confirms it.
    pub armed: bool,
    /// What a click does.
    pub action: Action,
    /// The entries of the menu it opens beside itself, instead of doing `action`.
    pub submenu: Vec<Self>,
}

/// The menu as drawn.
#[derive(Debug, Clone)]
pub struct MenuVm {
    /// Quick reactions (messages only): `(emoji, action)`.
    pub reactions: Vec<(&'static str, Action)>,
    /// They are over the menu, with an arrow at their end that does this; an entry does it
    /// otherwise.
    pub more_reactions: Option<Action>,
    /// The entries.
    pub items: Vec<MenuItem>,
}

fn item(icon: Option<Icon>, label: impl Into<String>, action: Action) -> MenuItem {
    MenuItem {
        icon,
        label: label.into(),
        danger: false,
        armed: false,
        action,
        submenu: Vec::new(),
    }
}

fn danger(icon: Option<Icon>, label: impl Into<String>, action: Action) -> MenuItem {
    MenuItem {
        danger: true,
        ..item(icon, label, action)
    }
}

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
pub(super) fn chat_command_icon(command: ChatCommand, state: &ChatState) -> Icon {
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

/// `text` with its first letter in upper case.
pub(super) fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    chars
        .next()
        .map(|first| first.to_uppercase().chain(chars).collect())
        .unwrap_or_default()
}

impl Session {
    /// The open menu as drawn. Text selected with the mouse in the message it is of can be
    /// copied and quoted.
    pub fn menu_vm(&self) -> Option<MenuVm> {
        let mut vm = match self.menu? {
            Menu::Chat { chat_id } => self.chat_menu_vm(chat_id),
            Menu::Message { message_id, .. } => {
                let msg = self.timeline.message(message_id)?;
                self.message_menu_vm(msg)
            }
            Menu::Send => {
                #[allow(unused_mut)]
                let mut items = vec![item(
                    Some(Icon::BellOff),
                    t!("composer-send-silent"),
                    Action::SendComposerSilent,
                )];
                #[cfg(feature = "scheduled-messages")]
                {
                    items.push(item(
                        Some(Icon::Schedule),
                        t!("composer-schedule-message"),
                        Action::Open(crate::session::Open::SchedulePrompt),
                    ));
                    items.push(item(
                        Some(Icon::Calendar),
                        t!("composer-view-scheduled"),
                        Action::Open(crate::session::Open::ScheduledMessages),
                    ));
                    items.push(item(
                        Some(Icon::Stash),
                        t!("composer-stash-draft"),
                        Action::StashComposer,
                    ));
                }
                MenuVm {
                    reactions: Vec::new(),
                    more_reactions: None,
                    items,
                }
            }
        };
        for item in &mut vm.items {
            item.icon = item.icon.map(|icon| self.icon(icon));
            for item in &mut item.submenu {
                item.icon = item.icon.map(|icon| self.icon(icon));
            }
        }
        Some(vm)
    }

    /// `icon`, or the one that stands for its thing while not each has its own.
    pub(super) fn icon(&self, icon: Icon) -> Icon {
        self.icon_or(icon, shared(icon))
    }

    /// `own` where each thing has an icon of its own, and `shared` elsewhere.
    pub(super) const fn icon_or(&self, own: Icon, shared: Icon) -> Icon {
        if self.config.own_icons { own } else { shared }
    }

    fn chat_menu_vm(&self, chat_id: i64) -> MenuVm {
        let st = self.store.chat_state(chat_id).unwrap_or_default();
        let op = |op: ChatOp| Action::Chat(op, chat_id);
        let mut items = Vec::new();
        if let Some(profile) = (chat_id != 0).then(|| op(ChatOp::Profile)) {
            items.push(item(Some(Icon::About), t!("menu-view-profile"), profile));
        }
        #[cfg(feature = "timed-ttl")]
        if chat_id != 0 {
            if self.config.menus.mute == Mute::Apart {
                items.push(item(
                    Some(Icon::MuteFor),
                    t!("menu-mute-for"),
                    op(ChatOp::TimedMute),
                ));
            }
            items.push(item(
                Some(Icon::Timer),
                t!("menu-auto-delete"),
                op(ChatOp::AutoDelete),
            ));
        }
        for command in ChatCommand::ALL {
            if command.unavailable(&st).is_some() {
                continue;
            }
            let label = capitalized(command.label(&st));
            let action = Self::chat_command(chat_id, command);
            let icon = Some(chat_command_icon(command, &st));
            #[cfg(feature = "timed-ttl")]
            if command == ChatCommand::ToggleMute
                && !st.is_muted
                && self.config.menus.mute == Mute::Together
            {
                items.push(MenuItem {
                    submenu: mute_menu(chat_id),
                    ..item(icon, t!("menu-mute-notifications"), action)
                });
                continue;
            }
            items.push(match &action {
                Action::Confirm { key, .. } if self.is_armed(key) => {
                    let label = t!("menu-once-more-to-confirm", label = command.label(&st));
                    MenuItem {
                        armed: true,
                        ..danger(icon, label, action)
                    }
                }
                Action::Confirm { .. } => danger(icon, label, action),
                _ => item(icon, label, action),
            });
            if command == ChatCommand::TogglePin && st.is_pinned {
                items.push(item(
                    Some(Icon::MoveUp),
                    t!("menu-move-pinned-up"),
                    op(ChatOp::MovePin(true)),
                ));
                items.push(item(
                    Some(Icon::MoveDown),
                    t!("menu-move-pinned-down"),
                    op(ChatOp::MovePin(false)),
                ));
            }
        }
        MenuVm {
            reactions: Vec::new(),
            more_reactions: None,
            items,
        }
    }

    fn message_menu_vm(&self, msg: &MessageEntry) -> MenuVm {
        let id = msg.id();
        let op = |op: MessageOp| Action::Message(op, id);
        let selection = self.timeline.text_selection.as_ref();
        let selected = selection
            .filter(|s| s.message_id == id)
            .and_then(TextSelection::selected)
            .filter(|s| !s.trim().is_empty());
        let mut items = vec![item(
            Some(Icon::Reply),
            t!("menu-reply"),
            op(MessageOp::Reply),
        )];
        if let Some(sel) = selected {
            items.push(item(
                Some(Icon::Quote),
                t!("menu-quote-reply"),
                op(MessageOp::QuoteReply(sel.to_owned())),
            ));
        }
        let full = msg.message_content_to_string();
        match selected {
            Some(sel) => items.push(item(
                Some(Icon::Copy),
                t!("menu-copy-selected-text"),
                op(MessageOp::CopyText(sel.to_owned())),
            )),
            None if !full.is_empty() => items.push(item(
                Some(Icon::Copy),
                t!("menu-copy-text"),
                op(MessageOp::Copy),
            )),
            None => {}
        }
        if msg.code_blocks_text().is_some() {
            items.push(item(
                Some(Icon::Code),
                t!("menu-copy-code"),
                op(MessageOp::CopyCode),
            ));
        }
        if msg.has_spoiler() {
            let shown = self.timeline.revealed_spoilers.contains(&id);
            items.push(item(
                Some(if shown { Icon::EyeOff } else { Icon::Eye }),
                if shown {
                    t!("menu-hide-spoiler")
                } else {
                    t!("menu-reveal-spoiler")
                },
                op(MessageOp::ToggleSpoiler),
            ));
        }
        if self.can_edit(msg) {
            items.push(item(Some(Icon::Edit), t!("menu-edit"), op(MessageOp::Edit)));
            if msg.media().is_some() {
                items.push(item(
                    Some(Icon::Replace),
                    t!("menu-replace-media"),
                    op(MessageOp::ReplaceMedia),
                ));
            }
        }
        if msg.can_be_forwarded() {
            items.push(item(
                Some(Icon::Forward),
                t!("menu-forward"),
                op(MessageOp::Forward),
            ));
        }
        if self.replied_here(msg).is_some() {
            items.push(item(
                Some(Icon::Jump),
                t!("menu-go-to-replied-message"),
                op(MessageOp::GoToReply),
            ));
        }
        if !msg.links().is_empty() {
            items.push(item(
                Some(Icon::Link),
                t!("menu-open-link"),
                op(MessageOp::OpenLink),
            ));
        }
        items.extend([
            item(
                Some(if msg.is_pinned() {
                    Icon::Unpin
                } else {
                    Icon::Pin
                }),
                if msg.is_pinned() {
                    t!("menu-unpin")
                } else {
                    t!("menu-pin")
                },
                if msg.is_pinned() {
                    op(MessageOp::TogglePin)
                } else {
                    op(MessageOp::PinPrompt)
                },
            ),
            item(Some(Icon::Select), t!("menu-select"), op(MessageOp::Select)),
            item(
                Some(Icon::Link),
                t!("menu-copy-message-link"),
                op(MessageOp::CopyLink),
            ),
        ]);
        let strip = self.config.menus.reactions == Reactions::Strip;
        if !strip {
            items.push(item(
                Some(Icon::Emoji),
                t!("menu-more-reactions"),
                op(MessageOp::LoadReactions),
            ));
        }
        if let Some(media) = msg.media() {
            items.push(item(
                Some(Icon::Photo),
                t!("menu-open-media"),
                op(MessageOp::OpenMedia),
            ));
            items.push(item(
                Some(Icon::Download),
                t!("menu-save-media"),
                op(MessageOp::SaveMedia),
            ));
            if matches!(
                media.kind,
                tgrs_core::model::MediaKind::Photo
                    | tgrs_core::model::MediaKind::Sticker
                    | tgrs_core::model::MediaKind::Animation
            ) {
                items.push(item(
                    Some(Icon::Copy),
                    t!("menu-copy-image"),
                    op(MessageOp::CopyImage),
                ));
            }
            if !media.suggested_file_name().is_empty() {
                items.push(item(
                    Some(Icon::Copy),
                    t!("menu-copy-filename"),
                    op(MessageOp::CopyFilename),
                ));
            }
            items.push(item(
                Some(Icon::Folder),
                t!("menu-show-in-folder"),
                op(MessageOp::ShowInFolder),
            ));
        }
        if !self.is_own(msg) {
            items.push(item(
                Some(Icon::Report),
                t!("menu-report"),
                op(MessageOp::Report),
            ));
        }
        #[cfg(feature = "timed-ttl")]
        if self.is_own(msg) {
            items.push(item(
                Some(Icon::Eye),
                t!("menu-seen-by"),
                op(MessageOp::SeenBy),
            ));
        }
        #[cfg(feature = "contacts")]
        if let Some(contact) = msg.contact() {
            if contact.user_id != 0 {
                items.push(item(
                    Some(Icon::Chat),
                    t!("menu-open-contact-chat"),
                    op(MessageOp::OpenContactChat),
                ));
            }
            items.push(item(
                Some(Icon::AddContact),
                t!("menu-add-contact"),
                op(MessageOp::AddContactFromMessage),
            ));
        }
        items.extend([
            danger(
                Some(Icon::Delete),
                t!("menu-delete-for-me"),
                op(MessageOp::Delete(false)),
            ),
            danger(
                Some(Icon::Delete),
                t!("menu-delete-for-everyone"),
                op(MessageOp::Delete(true)),
            ),
        ]);
        let reactions = if strip {
            STRIP_REACTIONS.as_slice()
        } else {
            QUICK_REACTIONS.as_slice()
        };
        MenuVm {
            reactions: reactions
                .iter()
                .map(|&e| (e, op(MessageOp::React(e.to_owned()))))
                .collect(),
            more_reactions: strip.then(|| op(MessageOp::LoadReactions)),
            items,
        }
    }
}

#[cfg(test)]
mod tests;
