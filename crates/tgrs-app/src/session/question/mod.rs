//! What is asked in a box over the window before something that can't be undone
//! (`[menus] confirm = "box"`).

use tgrs_core::model::{ChatCommand, ChatKind, ChatPeerKind};

use super::{
    Action, ChatOp, Effects, Session,
    shortcuts::{question_key, shortcut},
};
use crate::bridge::BackendCommand;

#[cfg(test)]
mod tests;

/// The open question.
#[derive(Debug, Clone)]
pub struct Question {
    /// What is asked.
    pub(super) ask: Ask,
    /// Its box is checked.
    pub(super) checked: bool,
}

/// What a yes does.
#[derive(Debug, Clone)]
pub(super) enum Ask {
    /// Deletes messages.
    Delete { chat_id: i64, message_ids: Vec<i64> },
    /// Pins a message.
    Pin { chat_id: i64, message_id: i64 },
    /// Unpins a message.
    Unpin { chat_id: i64, message_id: i64 },
    /// Does something else.
    Do(Box<Action>),
}

/// What the box to check in a question is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Check {
    /// It is deleted for the person of a private chat too.
    DeleteForOther,
    /// It is deleted for everyone in the group.
    DeleteForEveryone,
    /// It is pinned for the person of a private chat too.
    PinForOther,
    /// The members of the group are told.
    Notify,
}

impl Session {
    /// Whether the messages of this chat are the same for everyone in it, as in a supergroup or
    /// a channel. In another chat everyone has copies of their own.
    pub(super) fn is_shared(&self, chat_id: i64) -> bool {
        let peer = self.store.chats().get(&chat_id).map(|chat| chat.peer);
        matches!(peer, Some(ChatPeerKind::Supergroup { .. }))
    }

    /// Asks before `ask` is done.
    pub(super) fn ask(&mut self, ask: Ask) {
        self.menu = None;
        let checked = matches!(
            (&ask, self.check(&ask)),
            (Ask::Delete { .. }, Some(_)) | (_, Some(Check::Notify))
        );
        self.question = Some(Question { ask, checked });
    }

    /// Asks for whom to delete these messages of the open chat.
    pub(super) fn ask_to_delete(&mut self, message_ids: Vec<i64>) {
        let chat_id = self.open_chat_id();
        if chat_id != 0 && !message_ids.is_empty() {
            self.ask(Ask::Delete {
                chat_id,
                message_ids,
            });
        }
    }

    /// What the shortcut `chord` does now, if there is one: a question has keys of its own.
    pub fn shortcut(&self, chord: &str) -> Option<Action> {
        match self.question {
            Some(_) => question_key(chord),
            None => shortcut(chord),
        }
    }

    /// What there is to check in a question.
    pub(super) fn check(&self, ask: &Ask) -> Option<Check> {
        let chat = |chat_id| self.store.chat_state(chat_id).unwrap_or_default();
        match ask {
            Ask::Delete {
                chat_id,
                message_ids,
            } => match chat(*chat_id).kind {
                ChatKind::Private => Some(Check::DeleteForOther),
                ChatKind::Group if !self.is_shared(*chat_id) => {
                    let mut messages = message_ids.iter().map(|id| self.timeline.message(*id));
                    let own = messages.all(|msg| msg.is_some_and(|msg| self.is_own(msg)));
                    own.then_some(Check::DeleteForEveryone)
                }
                _ => None,
            },
            Ask::Pin { chat_id, .. } => match chat(*chat_id).kind {
                ChatKind::Private => Some(Check::PinForOther),
                ChatKind::Group => Some(Check::Notify),
                _ => None,
            },
            Ask::Unpin { .. } => None,
            Ask::Do(action) => {
                let Action::Chat(ChatOp::Run(command), chat_id) = **action else {
                    return None;
                };
                let state = chat(chat_id);
                let clears = command == ChatCommand::ClearHistory;
                match state.kind {
                    _ if !state.can_clear_history_for_everyone => None,
                    ChatKind::Private if clears || command == ChatCommand::Remove => {
                        Some(Check::DeleteForOther)
                    }
                    ChatKind::Group if clears => Some(Check::DeleteForEveryone),
                    _ => None,
                }
            }
        }
    }

    /// The answer to the open question was yes.
    pub(super) fn answer(&mut self, fx: &mut Effects) {
        let Some(Question { ask, checked }) = self.question.take() else {
            return;
        };
        let check = self.check(&ask);
        match ask {
            Ask::Delete {
                chat_id,
                message_ids,
            } => {
                let kind = self.store.chat_state(chat_id).unwrap_or_default().kind;
                self.timeline.selected.clear();
                let revoke = match (check, kind) {
                    (Some(_), _) => checked,
                    (None, ChatKind::Saved) => false,
                    // Nobody else has another copy of them
                    (None, ChatKind::Group) => self.is_shared(chat_id),
                    (None, _) => true,
                };
                fx.send(BackendCommand::DeleteMessages {
                    chat_id,
                    message_ids,
                    revoke,
                });
            }
            Ask::Pin {
                chat_id,
                message_id,
            } => fx.send(BackendCommand::PinMessage {
                chat_id,
                message_id,
                pin: true,
                silent: check == Some(Check::Notify) && !checked,
                only_for_self: check == Some(Check::PinForOther) && !checked,
            }),
            Ask::Unpin {
                chat_id,
                message_id,
            } => fx.send(BackendCommand::PinMessage {
                chat_id,
                message_id,
                pin: false,
                silent: false,
                only_for_self: false,
            }),
            Ask::Do(action) => {
                if let Action::Chat(ChatOp::Run(command), chat_id) = *action
                    && checked
                {
                    fx.send(BackendCommand::Chat {
                        command: ChatCommand::ClearHistoryForEveryone,
                        chat_id,
                    });
                    if command == ChatCommand::ClearHistory {
                        return;
                    }
                }
                self.update_into(*action, fx);
            }
        }
    }
}
