//! The graphical frontends' keyboard shortcuts: Telegram Desktop's. A frontend turns its
//! toolkit's key press into a chord with [`chord`] and looks it up with [`shortcut`], and
//! while the composer has the focus with [`composer_key`].

use std::ops::Range;

use super::{Action, Open};

/// Every shortcut: its chord, as [`chord`] writes it, and what it does.
pub fn shortcuts() -> Vec<(&'static str, Action)> {
    #[allow(unused_mut)]
    let mut list = vec![
        ("escape", Action::Dismiss),
        ("ctrl-c", Action::CopySelected),
        ("ctrl-f", Action::Open(Open::SearchMessages)),
        ("ctrl-k", Action::FocusChatFilter),
        ("alt-up", Action::StepChat(-1)),
        ("ctrl-pageup", Action::StepChat(-1)),
        ("alt-down", Action::StepChat(1)),
        ("ctrl-pagedown", Action::StepChat(1)),
        ("ctrl-tab", Action::StepMruChat(true)),
        ("ctrl-shift-tab", Action::StepMruChat(false)),
        ("ctrl-alt-home", Action::JumpEdgeChat(false)),
        ("ctrl-alt-end", Action::JumpEdgeChat(true)),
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
        ("ctrl-q", Action::Quit),
        ("ctrl-w", Action::Quit),
    ];
    #[cfg(feature = "contacts")]
    list.push(("ctrl-j", Action::Open(Open::Contacts)));
    #[cfg(feature = "scheduled-messages")]
    list.push(("ctrl-s", Action::StashComposer));
    list
}

/// What the shortcut `chord` does, if there is one.
pub fn shortcut(chord: &str) -> Option<Action> {
    shortcuts()
        .into_iter()
        .find_map(|(keys, action)| (keys == chord).then_some(action))
}

/// What `chord` does while something is asked in a box over the window: it says yes, checks what
/// there is to check, or closes the box or tgrs. Every other key does nothing then.
pub fn question_key(chord: &str) -> Option<Action> {
    match chord {
        "enter" => Some(Action::AnswerQuestion),
        "space" => Some(Action::CheckQuestion),
        "escape" => Some(Action::CloseQuestion),
        _ => shortcut(chord).filter(|action| matches!(action, Action::Quit)),
    }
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
    /// Wraps selection in `<u>…</u>` underline tags.
    Underline,
    /// Inserts a Markdown link `[selected](https://)` (context-aware `Ctrl+K` when composer is non-empty).
    InsertLink,
    /// Toggles `> ` blockquote prefixes on selected lines (`Ctrl+Shift+>`).
    Blockquote,
    /// Strips Markdown formatting delimiters from the selection (`Ctrl+Shift+N`).
    ClearFormatting,
}

/// Every key of the composer (disjoint from [`shortcuts`]).
///
/// Note: `ctrl-k` is context-aware — see [`is_composer_link_shortcut`].
pub const COMPOSER_KEYS: [(&str, ComposerKey); 11] = [
    ("up", ComposerKey::EditLast),
    ("ctrl-v", ComposerKey::Paste),
    ("ctrl-b", ComposerKey::Marks("**")),
    ("ctrl-i", ComposerKey::Marks("__")),
    ("ctrl-u", ComposerKey::Underline),
    ("ctrl-shift-x", ComposerKey::Marks("~~")),
    ("ctrl-shift-m", ComposerKey::Marks("`")),
    ("ctrl-shift-p", ComposerKey::Marks("||")),
    ("ctrl-shift-.", ComposerKey::Blockquote),
    ("ctrl-shift->", ComposerKey::Blockquote),
    ("ctrl-shift-n", ComposerKey::ClearFormatting),
];

/// Context-aware `Ctrl+K` check (matches Telegram Desktop): when the composer is focused
/// and has text or a selection, `Ctrl+K` inserts a Markdown link instead of focusing chat search.
pub fn is_composer_link_shortcut(chord: &str, composer_text: &str, has_selection: bool) -> bool {
    chord == "ctrl-k" && (has_selection || !composer_text.trim().is_empty())
}

/// What `chord` does in the composer, if it is one of its keys.
pub fn composer_key(chord: &str) -> Option<ComposerKey> {
    COMPOSER_KEYS
        .into_iter()
        .find_map(|(keys, key)| (keys == chord).then_some(key))
}

/// Applies a formatting [`ComposerKey`] to `text` and `selection`, returning the updated
/// `(text, selection)` or `None` for non-formatting keys (`EditLast`, `Paste`).
pub fn apply_composer_format(
    text: &str,
    selection: Range<usize>,
    key: ComposerKey,
) -> Option<(String, Range<usize>)> {
    match key {
        ComposerKey::Marks(marks) => Some(format_text(text, selection, marks)),
        ComposerKey::Underline => Some(format_pair(text, selection, "<u>", "</u>")),
        ComposerKey::InsertLink => Some(format_link(text, selection)),
        ComposerKey::Blockquote => Some(format_blockquote(text, selection)),
        ComposerKey::ClearFormatting => Some(clear_formatting(text, selection)),
        ComposerKey::EditLast | ComposerKey::Paste => None,
    }
}

/// Wraps `selection` inside asymmetric `open` / `close` tags, or unwraps if already wrapped.
pub fn format_pair(
    text: &str,
    selection: Range<usize>,
    open: &str,
    close: &str,
) -> (String, Range<usize>) {
    let start = text.floor_char_boundary(selection.start.min(selection.end));
    let end = text.ceil_char_boundary(selection.start.max(selection.end));
    let (before, selected, after) = (&text[..start], &text[start..end], &text[end..]);
    if !selected.is_empty()
        && let (Some(before), Some(after)) = (before.strip_suffix(open), after.strip_prefix(close))
    {
        let start = before.len();
        return (
            format!("{before}{selected}{after}"),
            start..start + selected.len(),
        );
    }
    let start = start + open.len();
    (
        format!("{before}{open}{selected}{close}{after}"),
        start..start + selected.len(),
    )
}

/// Inserts a Markdown link `[selected](https://)` placing the cursor/selection on the URL.
pub fn format_link(text: &str, selection: Range<usize>) -> (String, Range<usize>) {
    let start = text.floor_char_boundary(selection.start.min(selection.end));
    let end = text.ceil_char_boundary(selection.start.max(selection.end));
    let (before, selected, after) = (&text[..start], &text[start..end], &text[end..]);
    let label = if selected.is_empty() {
        "link"
    } else {
        selected
    };
    let url = "https://";
    let written = format!("{before}[{label}]({url}){after}");
    let url_start = before.len() + 1 + label.len() + 2;
    (written, url_start..url_start + url.len())
}

/// Toggles `> ` blockquote prefixes on every line touched by `selection`.
pub fn format_blockquote(text: &str, selection: Range<usize>) -> (String, Range<usize>) {
    let start = text.floor_char_boundary(selection.start.min(selection.end));
    let end = text.ceil_char_boundary(selection.start.max(selection.end));
    let (before, selected, after) = (&text[..start], &text[start..end], &text[end..]);
    let target = if selected.is_empty() { text } else { selected };
    let all_quoted = target
        .lines()
        .all(|l| l.starts_with("> ") || l.trim().is_empty());
    let transformed: String = target
        .split('\n')
        .map(|line| {
            if all_quoted {
                line.strip_prefix("> ").unwrap_or(line).to_owned()
            } else {
                format!("> {line}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    if selected.is_empty() {
        let len = transformed.len();
        (transformed, len..len)
    } else {
        let new_end = start + transformed.len();
        (format!("{before}{transformed}{after}"), start..new_end)
    }
}

/// Strips common Markdown formatting delimiters from `selection` (or the entire string if empty).
pub fn clear_formatting(text: &str, selection: Range<usize>) -> (String, Range<usize>) {
    let start = text.floor_char_boundary(selection.start.min(selection.end));
    let end = text.ceil_char_boundary(selection.start.max(selection.end));
    let strip = |s: &str| -> String {
        let mut out = s.to_owned();
        for token in ["**", "__", "~~", "||", "<u>", "</u>", "`"] {
            out = out.replace(token, "");
        }
        out.split('\n')
            .map(|l| l.strip_prefix("> ").unwrap_or(l))
            .collect::<Vec<_>>()
            .join("\n")
    };
    if start == end {
        let cleaned = strip(text);
        let len = cleaned.len();
        (cleaned, len..len)
    } else {
        let cleaned = strip(&text[start..end]);
        let new_end = start + cleaned.len();
        (
            format!("{}{cleaned}{}", &text[..start], &text[end..]),
            start..new_end,
        )
    }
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
