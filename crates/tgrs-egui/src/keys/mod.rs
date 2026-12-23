//! The keyboard on its way to egui: the session's shortcuts and the composer's keys are
//! taken out of the input first, for a text box would write the letter of `Ctrl+F`.

use egui::{Event, Key, Modifiers, RawInput};
use tgrs_app::session::{
    Action,
    shortcuts::{ComposerKey, also_for_text, chord, composer_key, shortcut},
};

/// What the keys taken out of the input do.
#[derive(Debug, Default)]
pub struct Pressed {
    /// The actions of the shortcuts, in order.
    pub actions: Vec<Action>,
    /// What is selected in the composer goes between these Markdown marks.
    pub marks: Option<&'static str>,
    /// `Ctrl+V`: egui has to be given what is on the clipboard.
    pub paste: bool,
}

/// Takes the session's keys out of `input`. `composer` is the text of the message box while
/// it has the focus.
pub fn take(input: &mut RawInput, composer: Option<&str>) -> Pressed {
    let mut found = Pressed::default();
    input.events = std::mem::take(&mut input.events)
        .into_iter()
        .filter_map(|event| match event {
            Event::Key {
                key,
                pressed,
                modifiers,
                ..
            } => match take_key(key, pressed, modifiers, composer, &mut found) {
                Pass::On => Some(event),
                Pass::As(event) => Some(event),
                Pass::Not => None,
            },
            event => Some(event),
        })
        .collect();
    found
}

/// What egui hears of a key.
enum Pass {
    On,
    As(Event),
    Not,
}

fn take_key(
    key: Key,
    pressed: bool,
    modifiers: Modifiers,
    composer: Option<&str>,
    found: &mut Pressed,
) -> Pass {
    let chord = chord(modifiers.ctrl, modifiers.alt, modifiers.shift, key.name());
    if let Some(action) = shortcut(&chord) {
        if pressed {
            found.actions.push(action);
        }
        if !also_for_text(&chord) {
            return Pass::Not;
        }
    }
    if let Some(text) = composer {
        match composer_key(&chord) {
            Some(ComposerKey::EditLast) if text.is_empty() => {
                if pressed {
                    found.actions.push(Action::EditLastOwn);
                }
                return Pass::Not;
            }
            Some(ComposerKey::Paste) if pressed => found.actions.push(Action::PasteIfNoText),
            Some(ComposerKey::Marks(marks)) => {
                if pressed {
                    found.marks = Some(marks);
                }
                return Pass::Not;
            }
            _ => {}
        }
    }
    match (chord.as_str(), key) {
        ("ctrl-c", _) | (_, Key::Copy) if pressed => Pass::As(Event::Copy),
        ("ctrl-x", _) | (_, Key::Cut) if pressed => Pass::As(Event::Cut),
        ("ctrl-v" | "shift-insert", _) | (_, Key::Paste) => {
            found.paste |= pressed;
            Pass::Not
        }
        _ => Pass::On,
    }
}

#[cfg(test)]
mod tests;
