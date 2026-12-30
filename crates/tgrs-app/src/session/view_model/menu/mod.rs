//! The menu opened on a chat, a message, or the send button: a right-click menu in a GUI,
//! a popup in the TUI.

use tgrs_assets::Icon;
use tgrs_core::model::{ChatCommand, MessageEntry};
use tgrs_i18n::t;

use crate::session::{Action, ChatOp, Menu, MessageOp, Session, text_selection::TextSelection};

/// Reactions offered at the top of a message's menu.
pub const QUICK_REACTIONS: [&str; 5] = ["👍", "❤️", "🔥", "🎉", "😂"];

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
}

/// The menu as drawn.
#[derive(Debug, Clone)]
pub struct MenuVm {
    /// Quick reactions (messages only): `(emoji, action)`.
    pub reactions: Vec<(&'static str, Action)>,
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
    }
}

fn danger(icon: Option<Icon>, label: impl Into<String>, action: Action) -> MenuItem {
    MenuItem {
        danger: true,
        ..item(icon, label, action)
    }
}

fn chat_command_icon(command: ChatCommand, muted: bool) -> Option<Icon> {
    Some(match command {
        ChatCommand::ToggleMute => {
            if muted {
                Icon::Bell
            } else {
                Icon::BellOff
            }
        }
        ChatCommand::TogglePin => Icon::Pin,
        ChatCommand::ToggleArchive => Icon::FolderArchive,
        ChatCommand::ToggleRead => Icon::CheckDouble,
        ChatCommand::ToggleBlock => Icon::Lock,
        ChatCommand::Remove | ChatCommand::ClearHistory | ChatCommand::ClearHistoryForEveryone => {
            Icon::Close
        }
        ChatCommand::Report => Icon::Info,
    })
}

/// `text` with its first letter in upper case.
fn capitalized(text: &str) -> String {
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
        Some(match self.menu? {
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
                        Some(Icon::Return),
                        t!("composer-schedule-message"),
                        Action::Open(crate::session::Open::SchedulePrompt),
                    ));
                    items.push(item(
                        Some(Icon::Info),
                        t!("composer-view-scheduled"),
                        Action::Open(crate::session::Open::ScheduledMessages),
                    ));
                    items.push(item(
                        Some(Icon::Pin),
                        t!("composer-stash-draft"),
                        Action::StashComposer,
                    ));
                }
                MenuVm {
                    reactions: Vec::new(),
                    items,
                }
            }
        })
    }

    fn chat_menu_vm(&self, chat_id: i64) -> MenuVm {
        let st = self.store.chat_state(chat_id).unwrap_or_default();
        let op = |op: ChatOp| Action::Chat(op, chat_id);
        let mut items = Vec::new();
        if let Some(profile) = (chat_id != 0).then(|| op(ChatOp::Profile)) {
            items.push(item(Some(Icon::Info), t!("menu-view-profile"), profile));
        }
        #[cfg(feature = "timed-ttl")]
        if chat_id != 0 {
            items.push(item(
                Some(Icon::BellOff),
                t!("menu-mute-for"),
                op(ChatOp::TimedMute),
            ));
            items.push(item(
                Some(Icon::Lock),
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
            let icon = chat_command_icon(command, st.is_muted);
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
                    Some(Icon::Pin),
                    t!("menu-move-pinned-up"),
                    op(ChatOp::MovePin(true)),
                ));
                items.push(item(
                    Some(Icon::Pin),
                    t!("menu-move-pinned-down"),
                    op(ChatOp::MovePin(false)),
                ));
            }
        }
        MenuVm {
            reactions: Vec::new(),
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
            Some(Icon::Return),
            t!("menu-reply"),
            op(MessageOp::Reply),
        )];
        if let Some(sel) = selected {
            items.push(item(
                Some(Icon::Return),
                t!("menu-quote-reply"),
                op(MessageOp::QuoteReply(sel.to_owned())),
            ));
        }
        let full = msg.message_content_to_string();
        match selected {
            Some(sel) => items.push(item(
                Some(Icon::Paste),
                t!("menu-copy-selected-text"),
                op(MessageOp::CopyText(sel.to_owned())),
            )),
            None if !full.is_empty() => items.push(item(
                Some(Icon::Paste),
                t!("menu-copy-text"),
                op(MessageOp::Copy),
            )),
            None => {}
        }
        if msg.code_blocks_text().is_some() {
            items.push(item(
                Some(Icon::Paste),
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
                    Some(Icon::Attach),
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
                Some(Icon::Return),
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
                Some(Icon::Pin),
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
            item(Some(Icon::Check), t!("menu-select"), op(MessageOp::Select)),
            item(
                Some(Icon::Link),
                t!("menu-copy-message-link"),
                op(MessageOp::CopyLink),
            ),
            item(
                Some(Icon::Emoji),
                t!("menu-more-reactions"),
                op(MessageOp::LoadReactions),
            ),
        ]);
        if let Some(media) = msg.media() {
            items.push(item(
                Some(Icon::Link),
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
                    Some(Icon::Paste),
                    t!("menu-copy-image"),
                    op(MessageOp::CopyImage),
                ));
            }
            if !media.suggested_file_name().is_empty() {
                items.push(item(
                    Some(Icon::Paste),
                    t!("menu-copy-filename"),
                    op(MessageOp::CopyFilename),
                ));
            }
            items.push(item(
                Some(Icon::FolderAll),
                t!("menu-show-in-folder"),
                op(MessageOp::ShowInFolder),
            ));
        }
        if !self.is_own(msg) {
            items.push(item(
                Some(Icon::Info),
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
                    Some(Icon::FolderPersonal),
                    t!("menu-open-contact-chat"),
                    op(MessageOp::OpenContactChat),
                ));
            }
            items.push(item(
                Some(Icon::FolderPersonal),
                t!("menu-add-contact"),
                op(MessageOp::AddContactFromMessage),
            ));
        }
        items.extend([
            danger(
                Some(Icon::Close),
                t!("menu-delete-for-me"),
                op(MessageOp::Delete(false)),
            ),
            danger(
                Some(Icon::Close),
                t!("menu-delete-for-everyone"),
                op(MessageOp::Delete(true)),
            ),
        ]);
        MenuVm {
            reactions: QUICK_REACTIONS
                .iter()
                .map(|&e| (e, op(MessageOp::React(e.to_owned()))))
                .collect(),
            items,
        }
    }
}

#[cfg(test)]
mod tests;
