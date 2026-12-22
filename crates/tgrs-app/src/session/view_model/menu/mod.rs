//! The menu opened on a chat or a message: a right-click menu in a GUI, a popup in the TUI.

use tgrs_core::model::{ChatCommand, ChatKind, MessageEntry, TdMessageSender};

use crate::session::{Action, ChatOp, Menu, MessageOp, Session};

/// Reactions offered at the top of a message's menu.
pub const QUICK_REACTIONS: [&str; 5] = ["👍", "❤️", "🔥", "🎉", "😂"];

/// An entry of the menu.
#[derive(Debug, Clone)]
pub struct MenuItem {
    /// What it says.
    pub label: String,
    /// It deletes or leaves (drawn in the danger colour).
    pub danger: bool,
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
    /// The open menu as drawn; `selected_text` is the text the user selected in the message
    /// with the mouse, for `Copy selected text` and `Quote & Reply`.
    pub fn menu_vm(&self, selected_text: Option<&str>) -> Option<MenuVm> {
        Some(match self.menu? {
            Menu::Chat { chat_id } => self.chat_menu_vm(chat_id),
            Menu::Message { message_id, .. } => {
                let msg = self.timeline.message(message_id)?;
                self.message_menu_vm(msg, selected_text)
            }
        })
    }

    fn chat_menu_vm(&self, chat_id: i64) -> MenuVm {
        let st = self.store.chat_state(chat_id).unwrap_or_default();
        let op = |op: ChatOp| Action::Chat(op, chat_id);
        let mut items = Vec::new();
        if let Some(profile) = (chat_id != 0).then(|| op(ChatOp::Profile)) {
            items.push(item("View profile", profile));
        }
        for command in ChatCommand::ALL {
            if command.unavailable(&st).is_some() {
                continue;
            }
            let label = capitalized(command.label(&st));
            let action = op(ChatOp::Run(command));
            items.push(if command.needs_confirmation() {
                let key = format!("chat-{chat_id}-{command:?}");
                let label = if self.is_armed(&key) {
                    format!("Click again: {}", command.label(&st))
                } else {
                    label
                };
                danger(
                    label,
                    Action::Confirm {
                        key,
                        action: Box::new(action),
                    },
                )
            } else {
                item(label, action)
            });
            if command == ChatCommand::TogglePin && st.is_pinned {
                items.push(item("Move pinned up", op(ChatOp::MovePin(true))));
                items.push(item("Move pinned down", op(ChatOp::MovePin(false))));
            }
        }
        MenuVm {
            reactions: Vec::new(),
            items,
        }
    }

    fn message_menu_vm(&self, msg: &MessageEntry, selected: Option<&str>) -> MenuVm {
        let id = msg.id();
        let op = |op: MessageOp| Action::Message(op, id);
        let selected = selected.filter(|s| !s.trim().is_empty());
        let mut items = vec![item("Reply", op(MessageOp::Reply))];
        if let Some(sel) = selected {
            items.push(item(
                "Quote & Reply",
                op(MessageOp::QuoteReply(sel.to_owned())),
            ));
        }
        let full = msg.message_content_to_string();
        match selected {
            Some(sel) => items.push(item(
                "Copy selected text",
                op(MessageOp::CopyText(sel.to_owned())),
            )),
            None if !full.is_empty() => items.push(item("Copy text", op(MessageOp::Copy))),
            None => {}
        }
        if msg.code_blocks_text().is_some() {
            items.push(item("Copy code", op(MessageOp::CopyCode)));
        }
        if msg.has_spoiler() {
            let shown = self.timeline.revealed_spoilers.contains(&id);
            items.push(item(
                if shown {
                    "Hide spoiler"
                } else {
                    "Reveal spoiler"
                },
                op(MessageOp::ToggleSpoiler),
            ));
        }
        // A channel's posts are nobody's own
        let in_channel = self.store.open_chat_kind() == Some(ChatKind::Channel);
        let mine = msg.sender() == TdMessageSender::User(self.store.me());
        if mine || in_channel {
            items.push(item("Edit", op(MessageOp::Edit)));
        }
        items.extend([
            item("Forward", op(MessageOp::Forward)),
            item(
                if msg.is_pinned() { "Unpin" } else { "Pin" },
                op(MessageOp::TogglePin),
            ),
            item("Select", op(MessageOp::Select)),
            item("Copy message link", op(MessageOp::CopyLink)),
            item("More reactions…", op(MessageOp::LoadReactions)),
        ]);
        if msg.media().is_some() {
            items.push(item("Open media", op(MessageOp::OpenMedia)));
            items.push(item("Save media", op(MessageOp::SaveMedia)));
        }
        items.extend([
            item("Report", op(MessageOp::Report)),
            danger("Delete for me", op(MessageOp::Delete(false))),
            danger("Delete for everyone", op(MessageOp::Delete(true))),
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
