//! A code that is typed into cells. A text box that isn't seen has the focus and what is typed;
//! its caret is in the cell that the next digit goes to.

use rune::{El, InputMode, Key, KeyEvent, Tx, el};
use tgrs_app::session::{
    Action, Input,
    auth::cells::{CellKey, Typed},
    view_model::auth::CellsVm,
};
use tgrs_rune_ui::{
    atoms::text_box::Look,
    molecules::cells::{Cell, cells},
};

use crate::app::{TelegramApp, input_key};

/// What `key` means in cells, if anything.
fn cell_key(key: &Key) -> Option<CellKey<'_>> {
    Some(match key {
        Key::Text(text) => CellKey::Text(text),
        Key::Right | Key::Down => CellKey::Next,
        Key::Left | Key::Up => CellKey::Before,
        Key::Home | Key::PageUp => CellKey::First,
        Key::End | Key::PageDown => CellKey::Last,
        Key::Delete => CellKey::Delete,
        Key::Backspace => CellKey::Backspace,
        _ => return None,
    })
}

impl TelegramApp {
    /// The cells of a code instead of a text box for it.
    pub(super) fn code_cells(&self, vm: &CellsVm, name: &str) -> El {
        let count = vm.count;
        let active = (self.typed_in == Some(Input::Auth)).then(|| self.active_cell(count));
        let shaken = vm.shaken;
        let mut digits = vm.digits.chars();
        let every = (0..count).map(|at| Cell {
            digit: digits.next(),
            active: active == Some(at),
            wrong: vm.wrong,
            shaken: match shaken.cell {
                Some(cell) if cell != at => 0,
                _ => shaken.times,
            },
        });
        let pressed = |at| {
            move |app: &mut Self, tx: &mut Tx| {
                app.go_to_cell(at);
                tx.focus_when_shown(input_key(Input::Auth), false);
            }
        };
        let every = cells(every, |at, cell| cell.on_background_press(pressed(at)));
        let field = self
            .followed(Input::Auth, self.text_box(Input::Auth, name, Look::Unseen))
            .input_mode(InputMode::Numeric)
            .on_input_key(move |app: &mut Self, event, _| app.type_into_cell(event, count))
            .on_input_paste(|app: &mut Self, pasted, _| {
                let code: String = pasted.text().chars().filter(char::is_ascii_digit).collect();
                if !code.is_empty() {
                    app.dispatch(Action::SetAuthInput(code));
                }
                true
            })
            .pin(Some(0.0), Some(0.0), Some(0.0), None);
        el().child(field).child(every)
    }

    /// The cell that the next digit goes to.
    fn active_cell(&self, count: usize) -> usize {
        let edit = self.edit_of(Input::Auth);
        edit.anchor.min(edit.focus).min(count - 1)
    }

    fn go_to_cell(&mut self, at: usize) {
        let edit = self.edit(Input::Auth);
        let at = at.min(edit.text.len());
        (edit.anchor, edit.focus) = (at, at);
    }

    fn type_into_cell(&mut self, event: &KeyEvent, count: usize) -> bool {
        let mods = event.mods;
        if mods.cmd || mods.ctrl || mods.alt || mods.logo {
            return false;
        }
        let Some(key) = cell_key(&event.key) else {
            return false;
        };
        let at = self.active_cell(count);
        match key.typed(&self.edit_of(Input::Auth).text, at, count) {
            Typed::Code(code, at) => {
                self.dispatch(Action::SetAuthInput(code));
                self.go_to_cell(at);
            }
            Typed::Goes(at) => self.go_to_cell(at),
            Typed::Refused => self.dispatch(Action::ShakeAuthCell(at)),
        }
        true
    }
}

#[cfg(test)]
mod tests;
