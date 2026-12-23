//! The keyboard on its way to Rune: the session's shortcuts and the composer's keys are
//! taken first, for a text box would do its own thing with them.

use rune::{Key, KeyEvent, Tx};
use tgrs_app::session::{
    Action, Input,
    shortcuts::{ComposerKey, also_for_text, chord, composer_key, format_text, shortcut},
};

use crate::app::{TelegramApp, input_key};

/// What the session calls `key`; `None` for one it has no use for.
fn name(key: &Key) -> Option<String> {
    let name = match key {
        Key::Text(text) => return Some(text.clone()),
        Key::Command(c) => return Some(c.to_string()),
        Key::Function(n) => return Some(format!("f{n}")),
        Key::Enter => "enter",
        Key::Escape => "escape",
        Key::Up => "up",
        Key::Down => "down",
        Key::Left => "left",
        Key::Right => "right",
        Key::Home => "home",
        Key::End => "end",
        Key::PageUp => "pageup",
        Key::PageDown => "pagedown",
        Key::Tab => "tab",
        _ => return None,
    };
    Some(name.to_owned())
}

/// Does what `event` is for; whether Rune shouldn't hear of it.
pub fn take(app: &mut TelegramApp, event: &KeyEvent, tx: &mut Tx) -> bool {
    let Some(name) = name(&event.key) else {
        return false;
    };
    let mods = event.mods;
    let chord = chord(mods.ctrl || mods.cmd, mods.alt, mods.shift, &name);
    if let Some(action) = shortcut(&chord) {
        app.dispatch(action);
        if !also_for_text(&chord) {
            return true;
        }
    }
    if tx.focused() != Some(input_key(Input::Composer)) {
        return false;
    }
    match composer_key(&chord) {
        Some(ComposerKey::EditLast) if app.session.composer.text.is_empty() => {
            app.dispatch(Action::EditLastOwn);
            true
        }
        // The text box pastes text
        Some(ComposerKey::Paste) => {
            app.dispatch(Action::PasteIfNoText);
            false
        }
        Some(ComposerKey::Marks(marks)) => {
            let edit = app.edit(Input::Composer);
            let selected = edit.anchor.min(edit.focus)..edit.anchor.max(edit.focus);
            let (written, selected) = format_text(&edit.text, selected, marks);
            app.dispatch(Action::SetComposerText(written));
            let edit = app.edit(Input::Composer);
            (edit.anchor, edit.focus) = (selected.start, selected.end);
            true
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
