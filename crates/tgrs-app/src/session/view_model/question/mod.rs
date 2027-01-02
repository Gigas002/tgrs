//! The question in a box over the window, if there is one.

use tgrs_core::model::{ChatCommand, ChatKind, ChatState};
use tgrs_i18n::t;

use crate::{
    bridge::BackendCommand,
    session::{
        Action, ChatOp, Session,
        question::{Ask, Check, Question},
    },
};

#[cfg(test)]
mod tests;

/// The question as drawn. A yes is [`Action::AnswerQuestion`], a no [`Action::CloseQuestion`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionVm {
    /// What is asked: paragraphs, with an empty line between them.
    pub text: String,
    /// Something to check ([`Action::CheckQuestion`]), and whether it is.
    pub check: Option<(String, bool)>,
    /// What a yes is called.
    pub yes: &'static str,
    /// It destroys something.
    pub danger: bool,
}

/// What is asked, and what a yes is called.
type Words = (String, &'static str);

impl Session {
    /// The open question.
    pub fn question_vm(&self) -> Option<QuestionVm> {
        let Question { ask, checked } = self.question.as_ref()?;
        let check = self.check(ask);
        let chat_id = match ask {
            Ask::Delete { chat_id, .. } | Ask::Pin { chat_id, .. } | Ask::Unpin { chat_id, .. } => {
                *chat_id
            }
            Ask::Do(action) => match **action {
                Action::Chat(_, chat_id) => chat_id,
                _ => 0,
            },
        };
        let state = self.store.chat_state(chat_id).unwrap_or_default();
        let (text, yes) = match ask {
            Ask::Delete { message_ids, .. } => {
                let shared = self.is_shared(chat_id);
                delete_words(state.kind, shared, message_ids.len(), check)
            }
            Ask::Pin { .. } => {
                let text = match state.kind {
                    ChatKind::Group => t!("question-pin-in-group"),
                    _ => t!("question-pin"),
                };
                (text.to_owned(), t!("menu-pin"))
            }
            Ask::Unpin { .. } => (t!("question-unpin").to_owned(), t!("menu-unpin")),
            Ask::Do(action) => self.words_of(action, &state, check),
        };
        let person = || {
            let person = self.store.chat_user(chat_id).map(|user| user.first_name);
            let person = person.filter(|name| !name.is_empty());
            person.unwrap_or_else(|| state.title.clone())
        };
        let check = check.map(|check| {
            let label = match check {
                Check::DeleteForOther => t!("question-delete-for-other", person = person()),
                Check::DeleteForEveryone => t!("question-delete-for-everyone").to_owned(),
                Check::PinForOther => t!("question-pin-for-other", person = person()),
                Check::Notify => t!("question-notify").to_owned(),
            };
            (label, *checked)
        });
        Some(QuestionVm {
            text,
            check,
            yes,
            danger: !matches!(ask, Ask::Pin { .. } | Ask::Unpin { .. }),
        })
    }

    /// The words for something that is `action`, to the chat in `state` if it is one's.
    fn words_of(&self, action: &Action, state: &ChatState, check: Option<Check>) -> Words {
        let command = match action {
            Action::Chat(ChatOp::Run(command), _) => return chat_words(*command, state, check),
            Action::Command(command) => command,
            _ => return (t!("question-sure").to_owned(), t!("question-continue")),
        };
        let (text, yes) = match command {
            BackendCommand::LogOut => (t!("question-log-out"), t!("drawer-log-out")),
            BackendCommand::TerminateAllOtherSessions => (
                t!("question-terminate-others"),
                t!("question-terminate-yes"),
            ),
            BackendCommand::TerminateSession { .. } => {
                (t!("question-terminate"), t!("question-terminate-yes"))
            }
            #[cfg(feature = "extended-profile")]
            BackendCommand::DisconnectAllWebSessions => {
                (t!("question-disconnect"), t!("question-disconnect-yes"))
            }
            BackendCommand::ClearCache(_) => {
                (t!("question-clear-cache"), t!("question-clear-cache-yes"))
            }
            #[cfg(feature = "contacts")]
            BackendCommand::DeleteContact(user_id) => {
                let name = self.store.users().get(user_id).map(|user| user.full_name());
                let name = name.unwrap_or_default();
                let text = t!("question-delete-contact", contact = name);
                return (text, t!("question-delete-yes"));
            }
            _ => (t!("question-sure"), t!("question-continue")),
        };
        (text.to_owned(), yes)
    }
}

/// A question, and what explains it.
fn with(text: String, hint: &str) -> String {
    format!("{text}\n\n{hint}")
}

/// Asks whether `count` messages of a chat of this kind, `shared` if they are the same for
/// everyone in it, are to be deleted.
fn delete_words(kind: ChatKind, shared: bool, count: usize, check: Option<Check>) -> Words {
    let text = t!("question-delete", count = count);
    let text = match kind {
        _ if check.is_some() => text,
        ChatKind::Group if shared => {
            with(text, &t!("question-delete-hint-everyone", count = count))
        }
        ChatKind::Group => with(text, &t!("question-delete-hint-me-in-chat", count = count)),
        ChatKind::Bot => with(text, &t!("question-delete-hint-me", count = count)),
        _ => text,
    };
    (text, t!("question-delete-yes"))
}

/// Asks whether `command` is to be done to the chat in `state`.
fn chat_words(command: ChatCommand, state: &ChatState, check: Option<Check>) -> Words {
    let name = state.title.as_str();
    let delete = t!("question-delete-yes");
    match (command, state.kind) {
        (ChatCommand::Remove, ChatKind::Channel) => (
            t!("question-leave-channel").to_owned(),
            t!("question-leave-yes"),
        ),
        (ChatCommand::Remove, ChatKind::Group) => (
            t!("question-leave-group").to_owned(),
            t!("question-leave-yes"),
        ),
        (_, ChatKind::Saved) => {
            let text = t!("question-clear-saved").to_owned();
            (with(text, t!("question-no-undo")), delete)
        }
        (_, ChatKind::Group | ChatKind::Channel) => {
            let text = with(
                t!("question-clear-group", group = name),
                t!("question-no-undo"),
            );
            let own = command == ChatCommand::ClearHistory
                && state.kind == ChatKind::Group
                && check.is_none();
            let text = if own {
                with(text, t!("question-clear-hint-me"))
            } else {
                text
            };
            (text, delete)
        }
        _ => {
            let text = t!("question-clear", contact = name);
            (with(text, t!("question-no-undo")), delete)
        }
    }
}
