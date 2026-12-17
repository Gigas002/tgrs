//! What the profile editor shows, from its state: a line for each field, and the status.

use super::{EditProfile, HINT, Status};
use crate::ui::text_input::TextInput;
use tgrs_core::model::ProfileField;

/// The window's title.
const TITLE: &str = "Edit your profile";

/// The profile editor.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EditProfileVm {
    /// The frame's title.
    pub title: String,
    /// The fields, top to bottom.
    pub fields: Vec<Field>,
    /// Under the fields.
    pub status: Note,
    /// Whether the cursor shows, in the active field.
    pub cursor: bool,
}

/// A field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Field {
    /// What it is.
    pub label: String,
    /// Before the text: `@` for the username.
    pub prefix: String,
    /// Its text, with the cursor.
    pub input: TextInput,
    /// Whether it's the one being edited.
    pub active: bool,
}

/// The line under the fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Note {
    /// What the keys do.
    Hint(String),
    /// Loading or saving.
    Progress(String),
    /// What went wrong.
    Error(String),
}

/// What `editor` shows.
pub fn build(editor: &EditProfile) -> EditProfileVm {
    EditProfileVm {
        title: TITLE.to_owned(),
        fields: ProfileField::ALL
            .into_iter()
            .enumerate()
            .map(|(row, field)| Field {
                label: field.label().to_owned(),
                prefix: if field == ProfileField::Username {
                    "@"
                } else {
                    " "
                }
                .to_owned(),
                input: editor.inputs[row].clone(),
                active: field == editor.field,
            })
            .collect(),
        status: match &editor.status {
            Status::Loading => Note::Progress("Loading…".to_owned()),
            Status::Hint => Note::Hint(HINT.to_owned()),
            Status::Saving => Note::Progress("Saving…".to_owned()),
            Status::Error(message) => Note::Error(message.clone()),
        },
        cursor: editor.focused && editor.editable(),
    }
}

#[cfg(test)]
mod tests;
