//! What the find chat popup shows, from its state.

use super::{FindChat, Status};
use crate::ui::text_input::TextInput;

const TITLE: &str = "Open chat by username";
/// Shown under the input until something else is.
const HINT: &str = "enter opens the chat, esc closes";

/// The find chat popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FindChatVm {
    /// The frame's title.
    pub title: String,
    /// Before the input.
    pub prompt: String,
    /// What was typed, with the cursor.
    pub input: TextInput,
    /// The line under the input.
    pub note: Note,
    /// Whether the cursor shows.
    pub focused: bool,
}

/// The line under the input.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// What the keys do.
    Hint(String),
    /// Looking the username up.
    Progress(String),
    /// What went wrong.
    Error(String),
}

/// What `find` shows.
pub fn build(find: &FindChat) -> FindChatVm {
    FindChatVm {
        title: TITLE.to_owned(),
        prompt: "@ ".to_owned(),
        input: find.input.clone(),
        note: match &find.status {
            Status::Hint => Note::Hint(HINT.to_owned()),
            Status::Searching => Note::Progress("Searching…".to_owned()),
            Status::Error(message) => Note::Error(message.clone()),
        },
        focused: find.focused,
    }
}

#[cfg(test)]
mod tests;
