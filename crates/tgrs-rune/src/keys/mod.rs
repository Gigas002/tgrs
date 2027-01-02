//! The keyboard on its way to Rune: the session's shortcuts and the composer's keys are
//! taken first, for a text box would do its own thing with them.

use rune::{Key, KeyEvent, Tx};
use tgrs_app::session::{
    Action, Input,
    shortcuts::{
        ComposerKey, also_for_text, apply_composer_format, chord, composer_key,
        is_composer_link_shortcut,
    },
};

use crate::{
    app::{TelegramApp, input_key},
    screens::question::NO,
};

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
    let composer_focused = tx.focused() == Some(input_key(Input::Composer));
    if composer_focused {
        if app.session.send_with_ctrl_enter() {
            if chord == "ctrl-enter" {
                app.dispatch(Action::SendComposer);
                return true;
            }
            if chord == "enter" {
                let edit = app.edit(Input::Composer);
                edit.insert("\n");
                let text = edit.text.clone();
                app.dispatch(Action::SetComposerText(text));
                return true;
            }
        }
        if app.session.composer_autocomplete().is_some() {
            match chord.as_str() {
                "up" => {
                    app.dispatch(Action::StepAutocomplete(-1));
                    return true;
                }
                "down" => {
                    app.dispatch(Action::StepAutocomplete(1));
                    return true;
                }
                "tab" => {
                    app.dispatch(Action::AcceptAutocomplete(None));
                    return true;
                }
                _ => {}
            }
        }
        let edit = app.edit(Input::Composer);
        let selected = edit.anchor.min(edit.focus)..edit.anchor.max(edit.focus);
        let has_selection = selected.start != selected.end;
        if is_composer_link_shortcut(&chord, &edit.text, has_selection)
            && let Some((written, selected)) =
                apply_composer_format(&edit.text, selected, ComposerKey::InsertLink)
        {
            app.dispatch(Action::SetComposerText(written));
            let edit = app.edit(Input::Composer);
            (edit.anchor, edit.focus) = (selected.start, selected.end);
            return true;
        }
    }
    // That button is pressed then, and what a yes is for otherwise
    if chord == "enter" && tx.focused() == Some(NO) {
        return false;
    }
    if let Some(action) = app.session.shortcut(&chord) {
        app.dispatch(action);
        if !also_for_text(&chord) {
            return true;
        }
    }
    if !composer_focused {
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
        Some(key) => {
            let edit = app.edit(Input::Composer);
            let selected = edit.anchor.min(edit.focus)..edit.anchor.max(edit.focus);
            let Some((written, selected)) = apply_composer_format(&edit.text, selected, key) else {
                return false;
            };
            app.dispatch(Action::SetComposerText(written));
            let edit = app.edit(Input::Composer);
            (edit.anchor, edit.focus) = (selected.start, selected.end);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests;
