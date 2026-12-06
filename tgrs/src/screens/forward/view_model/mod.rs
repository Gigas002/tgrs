//! What the forward popup shows, from its state: the search, the option, the chats that
//! match in view, and the keys.

use super::{Forward, HINT, MAX_ROWS};
use crate::ui::text_input::TextInput;

/// The forward popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForwardVm {
    /// The frame's title.
    pub title: String,
    /// Before the input.
    pub prompt: String,
    /// What was typed, with the cursor.
    pub input: TextInput,
    /// The send-a-copy option, checked or not.
    pub option: String,
    /// The chats in view, top to bottom.
    pub chats: Vec<String>,
    /// What to say when no chat matches.
    pub empty: Option<String>,
    /// The highlighted chat, among `chats`.
    pub selected: usize,
    /// The first matching chat in view.
    pub offset: usize,
    /// Rows the list takes: at least one, at most the twelve in view.
    pub rows: usize,
    /// The keys.
    pub hint: String,
    /// Whether the cursor shows.
    pub focused: bool,
}

/// What `forward` shows: None while it's closed.
pub fn build(forward: &Forward) -> Option<ForwardVm> {
    if !forward.visible {
        return None;
    }
    let check = if forward.send_copy { "[x]" } else { "[ ]" };
    let offset = (forward.selected + 1).saturating_sub(MAX_ROWS);
    Some(ForwardVm {
        title: title(forward),
        prompt: "To: ".to_owned(),
        input: forward.input.clone(),
        option: format!("{check} without the original author"),
        chats: forward
            .shown
            .iter()
            .skip(offset)
            .take(MAX_ROWS)
            .map(|index| {
                let chat = &forward.chats[*index];
                format!("{} {}", chat.kind.icon(), chat.chat_name)
            })
            .collect(),
        empty: forward
            .shown
            .is_empty()
            .then(|| "No chat matches".to_owned()),
        selected: forward.selected - offset,
        offset,
        rows: forward.shown.len().clamp(1, MAX_ROWS),
        hint: HINT.to_owned(),
        focused: forward.focused,
    })
}

fn title(forward: &Forward) -> String {
    match forward.message_ids.len() {
        1 => "Forward message".to_owned(),
        n => format!("Forward {n} messages"),
    }
}

#[cfg(test)]
mod tests;
