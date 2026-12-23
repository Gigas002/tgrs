//! The menu opened on a chat or a message: a right-click menu in a GUI, a popup in the TUI.

use tgrs_core::model::{ChatCommand, MessageEntry};
use tgrs_i18n::t;

use crate::session::{Action, ChatOp, Menu, MessageOp, Session, text_selection::TextSelection};

/// Reactions offered at the top of a message's menu.
pub const QUICK_REACTIONS: [&str; 5] = ["👍", "❤️", "🔥", "🎉", "😂"];

/// An entry of the menu.
#[derive(Debug, Clone)]
pub struct MenuItem {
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

fn item(label: impl Into<String>, action: Action) -> MenuItem {
    MenuItem {
        label: label.into(),
        danger: false,
        armed: false,
        action,
    }
}

fn danger(label: impl Into<String>, action: Action) -> MenuItem {
    MenuItem {
        danger: true,
        ..item(label, action)
    }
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
        })
    }

    fn chat_menu_vm(&self, chat_id: i64) -> MenuVm {
        let st = self.store.chat_state(chat_id).unwrap_or_default();
        let op = |op: ChatOp| Action::Chat(op, chat_id);
        let mut items = Vec::new();
        if let Some(profile) = (chat_id != 0).then(|| op(ChatOp::Profile)) {
            items.push(item(t!("menu-view-profile"), profile));
        }
        for command in ChatCommand::ALL {
            if command.unavailable(&st).is_some() {
                continue;
            }
            let label = capitalized(command.label(&st));
            let action = Self::chat_command(chat_id, command);
            items.push(match &action {
                Action::Confirm { key, .. } if self.is_armed(key) => {
                    let label = t!("menu-once-more-to-confirm", label = command.label(&st));
                    MenuItem {
                        armed: true,
                        ..danger(label, action)
                    }
                }
                Action::Confirm { .. } => danger(label, action),
                _ => item(label, action),
            });
            if command == ChatCommand::TogglePin && st.is_pinned {
                items.push(item(t!("menu-move-pinned-up"), op(ChatOp::MovePin(true))));
                items.push(item(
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
        let mut items = vec![item(t!("menu-reply"), op(MessageOp::Reply))];
        if let Some(sel) = selected {
            items.push(item(
                t!("menu-quote-reply"),
                op(MessageOp::QuoteReply(sel.to_owned())),
            ));
        }
        let full = msg.message_content_to_string();
        match selected {
            Some(sel) => items.push(item(
                t!("menu-copy-selected-text"),
                op(MessageOp::CopyText(sel.to_owned())),
            )),
            None if !full.is_empty() => items.push(item(t!("menu-copy-text"), op(MessageOp::Copy))),
            None => {}
        }
        if msg.code_blocks_text().is_some() {
            items.push(item(t!("menu-copy-code"), op(MessageOp::CopyCode)));
        }
        if msg.has_spoiler() {
            let shown = self.timeline.revealed_spoilers.contains(&id);
            items.push(item(
                if shown {
                    t!("menu-hide-spoiler")
                } else {
                    t!("menu-reveal-spoiler")
                },
                op(MessageOp::ToggleSpoiler),
            ));
        }
        if self.can_edit(msg) {
            items.push(item(t!("menu-edit"), op(MessageOp::Edit)));
        }
        if msg.can_be_forwarded() {
            items.push(item(t!("menu-forward"), op(MessageOp::Forward)));
        }
        if self.replied_here(msg).is_some() {
            items.push(item(
                t!("menu-go-to-replied-message"),
                op(MessageOp::GoToReply),
            ));
        }
        if !msg.links().is_empty() {
            items.push(item(t!("menu-open-link"), op(MessageOp::OpenLink)));
        }
        items.extend([
            item(
                if msg.is_pinned() {
                    t!("menu-unpin")
                } else {
                    t!("menu-pin")
                },
                op(MessageOp::TogglePin),
            ),
            item(t!("menu-select"), op(MessageOp::Select)),
            item(t!("menu-copy-message-link"), op(MessageOp::CopyLink)),
            item(t!("menu-more-reactions"), op(MessageOp::LoadReactions)),
        ]);
        if msg.media().is_some() {
            items.push(item(t!("menu-open-media"), op(MessageOp::OpenMedia)));
            items.push(item(t!("menu-save-media"), op(MessageOp::SaveMedia)));
        }
        if !self.is_own(msg) {
            items.push(item(t!("menu-report"), op(MessageOp::Report)));
        }
        items.extend([
            danger(t!("menu-delete-for-me"), op(MessageOp::Delete(false))),
            danger(t!("menu-delete-for-everyone"), op(MessageOp::Delete(true))),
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
