//! The graphical frontends' keyboard shortcuts: Telegram Desktop's. A frontend turns its
//! toolkit's key press into a chord with [`chord`] and looks it up with [`shortcut`].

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

#[cfg(test)]
mod tests;
