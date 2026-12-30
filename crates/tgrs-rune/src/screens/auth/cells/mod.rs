//! A code that is typed into cells. A text box that isn't seen has the focus and what is typed;
//! its caret is in the cell that the next digit goes to.

use rune::{El, InputMode, Key, KeyEvent, Tx, el};
use tgrs_app::session::{Action, Input, view_model::auth::CellsVm};
use tgrs_rune_ui::{
    atoms::text_box::Look,
    molecules::cells::{Cell, cells},
};

use crate::app::{TelegramApp, input_key};

/// What a key does in cells.
#[derive(Debug, PartialEq, Eq)]
enum Typed {
    /// This is the code now, and that cell the active one.
    Code(String, usize),
    /// Another cell is active.
    Goes(usize),
    /// It has no place there.
    Refused,
    /// It is nothing for cells.
    Other,
}

/// `key` is pressed in cell `at` of `count`, of which the first ones have the digits of `code`.
fn typed(key: &Key, code: &str, at: usize, count: usize) -> Typed {
    // After the last digit nothing can be typed
    let last = code.len().min(count - 1);
    let before = &code[..at];
    let after = code.get(at + 1..).unwrap_or_default();
    match key {
        Key::Text(text) if text == " " => Typed::Goes(if at < last { at + 1 } else { 0 }),
        Key::Text(text) if text.chars().all(|c| c.is_ascii_digit()) => {
            Typed::Code(format!("{before}{text}{after}"), (at + 1).min(count - 1))
        }
        Key::Text(_) => Typed::Refused,
        Key::Right | Key::Down => Typed::Goes(if at < last { at + 1 } else { 0 }),
        Key::Left | Key::Up => Typed::Goes(at.checked_sub(1).unwrap_or(last)),
        Key::Home | Key::PageUp => Typed::Goes(0),
        Key::End | Key::PageDown => Typed::Goes(last),
        Key::Delete => Typed::Code(format!("{before}{after}"), at),
        Key::Backspace if at < code.len() => Typed::Code(format!("{before}{after}"), at),
        Key::Backspace => {
            let at = at.saturating_sub(1);
            Typed::Code(code[..at].to_owned(), at)
        }
        _ => Typed::Other,
    }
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
        let at = self.active_cell(count);
        match typed(&event.key, &self.edit_of(Input::Auth).text, at, count) {
            Typed::Code(code, at) => {
                self.dispatch(Action::SetAuthInput(code));
                self.go_to_cell(at);
            }
            Typed::Goes(at) => self.go_to_cell(at),
            Typed::Refused => self.dispatch(Action::ShakeAuthCell(at)),
            Typed::Other => return false,
        }
        true
    }
}

#[cfg(test)]
mod tests;
