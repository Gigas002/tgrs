//! The graphical frontends' keyboard shortcuts: Telegram Desktop's. A frontend turns its
//! toolkit's key press into a chord with [`chord`] and looks it up with [`shortcut`], and
//! while the composer has the focus with [`composer_key`].

use std::ops::Range;

use super::{Action, Open};

/// Every shortcut: its chord, as [`chord`] writes it, and what it does.
pub fn shortcuts() -> Vec<(&'static str, Action)> {
    vec![
        ("escape", Action::Dismiss),
        ("ctrl-c", Action::CopySelected),
        ("ctrl-f", Action::Open(Open::SearchMessages)),
        ("ctrl-k", Action::FocusChatFilter),
        ("alt-up", Action::StepChat(-1)),
        ("ctrl-pageup", Action::StepChat(-1)),
        ("alt-down", Action::StepChat(1)),
        ("ctrl-pagedown", Action::StepChat(1)),
        ("ctrl-shift-up", Action::StepFolder(-1)),
        ("ctrl-shift-down", Action::StepFolder(1)),
        ("ctrl-0", Action::OpenSavedMessages),
        ("ctrl-9", Action::ToggleArchiveFolder),
        ("ctrl-1", Action::OpenPinnedSlot(0)),
        ("ctrl-2", Action::OpenPinnedSlot(1)),
        ("ctrl-3", Action::OpenPinnedSlot(2)),
        ("ctrl-4", Action::OpenPinnedSlot(3)),
        ("ctrl-5", Action::OpenPinnedSlot(4)),
        ("ctrl-6", Action::OpenPinnedSlot(5)),
        ("ctrl-7", Action::OpenPinnedSlot(6)),
        ("ctrl-8", Action::OpenPinnedSlot(7)),
        ("ctrl-r", Action::MarkOpenChatRead),
    ]
}

/// What the shortcut `chord` does, if there is one.
pub fn shortcut(chord: &str) -> Option<Action> {
    shortcuts()
        .into_iter()
        .find_map(|(keys, action)| (keys == chord).then_some(action))
}

/// The chord of `key` (a character, or a name such as `escape` or `pageup`) with the
/// modifiers held, e.g. `ctrl-shift-up`.
pub fn chord(ctrl: bool, alt: bool, shift: bool, key: &str) -> String {
    let mut chord = String::new();
    for (held, name) in [(ctrl, "ctrl-"), (alt, "alt-"), (shift, "shift-")] {
        if held {
            chord.push_str(name);
        }
    }
    chord.push_str(&key.to_lowercase());
    chord
}

/// Whether the text box with the focus should have the key press as well: it copies its
/// own selection, and Escape ends its input method's composition.
pub fn also_for_text(chord: &str) -> bool {
    matches!(chord, "escape" | "ctrl-c")
}

/// What a key does in the composer, besides what a text box does with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ComposerKey {
    /// Edits the last own message when nothing is written ([`Action::EditLastOwn`]).
    EditLast,
    /// Pastes text itself, or else [`Action::PasteIfNoText`].
    Paste,
    /// Puts the selection between these Markdown marks ([`format_text`]).
    Marks(&'static str),
}

/// Every key of the composer.
pub const COMPOSER_KEYS: [(&str, ComposerKey); 7] = [
    ("up", ComposerKey::EditLast),
    ("ctrl-v", ComposerKey::Paste),
    ("ctrl-b", ComposerKey::Marks("**")),
    ("ctrl-i", ComposerKey::Marks("__")),
    ("ctrl-shift-x", ComposerKey::Marks("~~")),
    ("ctrl-shift-m", ComposerKey::Marks("`")),
    ("ctrl-shift-p", ComposerKey::Marks("||")),
];

/// What `chord` does in the composer, if it is one of its keys.
pub fn composer_key(chord: &str) -> Option<ComposerKey> {
    COMPOSER_KEYS
        .into_iter()
        .find_map(|(keys, key)| (keys == chord).then_some(key))
}

/// Puts what is selected in `text` (a byte range) between `marks`, or takes them away when
/// it already is; with the selection after that. Nothing selected puts the cursor between
/// new marks.
pub fn format_text(text: &str, selection: Range<usize>, marks: &str) -> (String, Range<usize>) {
    let start = text.floor_char_boundary(selection.start.min(selection.end));
    let end = text.ceil_char_boundary(selection.start.max(selection.end));
    let (before, selected, after) = (&text[..start], &text[start..end], &text[end..]);
    if !selected.is_empty()
        && let (Some(before), Some(after)) = (before.strip_suffix(marks), after.strip_prefix(marks))
    {
        let start = before.len();
        return (
            format!("{before}{selected}{after}"),
            start..start + selected.len(),
        );
    }
    let start = start + marks.len();
    (
        format!("{before}{marks}{selected}{marks}{after}"),
        start..start + selected.len(),
    )
}

/// All of `text` between `marks`, or without them when it already is: for a toolkit that
/// doesn't tell what is selected.
pub fn format_all(text: &str, marks: &str) -> String {
    let inside = text
        .strip_prefix(marks)
        .and_then(|text| text.strip_suffix(marks));
    match inside {
        Some(inside) => inside.to_owned(),
        None if text.is_empty() => String::new(),
        None => format_text(text, 0..text.len(), marks).0,
    }
}

#[cfg(test)]
mod tests;
