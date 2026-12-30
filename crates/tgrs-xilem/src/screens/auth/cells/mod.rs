//! A code that is typed into cells: one of them is the one that the next digit goes to.

use tgrs_app::session::{
    Action, Input,
    auth::cells::{CellKey, Typed},
    view_model::auth::CellsVm,
};
use tgrs_xilem_ui::molecules::cells::{Cell, Cells, CellsEvent, cells};
use xilem::{
    WidgetView,
    masonry::core::keyboard::{Key, NamedKey},
};

use super::Any;
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// What `key` means in cells, if anything.
fn cell_key(key: &Key) -> Option<CellKey<'_>> {
    Some(match key {
        Key::Character(text) => CellKey::Text(text),
        Key::Named(NamedKey::ArrowRight | NamedKey::ArrowDown) => CellKey::Next,
        Key::Named(NamedKey::ArrowLeft | NamedKey::ArrowUp) => CellKey::Before,
        Key::Named(NamedKey::Home | NamedKey::PageUp) => CellKey::First,
        Key::Named(NamedKey::End | NamedKey::PageDown) => CellKey::Last,
        Key::Named(NamedKey::Delete) => CellKey::Delete,
        Key::Named(NamedKey::Backspace) => CellKey::Backspace,
        Key::Named(_) => return None,
    })
}

/// The cells of a code called `name`, instead of a text box for it.
pub(super) fn code_cells(state: &AppState, vm: &CellsVm, name: &str) -> Any {
    let (count, shaken) = (vm.count, vm.shaken);
    let mut digits = vm.digits.chars();
    let every = (0..count).map(|at| Cell {
        digit: digits.next(),
        shaken: match shaken.cell {
            Some(cell) if cell != at => 0,
            _ => shaken.times,
        },
    });
    let has = Cells {
        cells: every.collect(),
        active: active_cell(state, count),
        wrong: vm.wrong,
        name: name.into(),
        focus: state.focus_request(Input::Auth),
    };
    let done = move |state: &mut AppState, event| type_into_cell(state, event, count);
    cells(has, state.theme, done).boxed()
}

/// The cell that the next digit goes to.
fn active_cell(state: &AppState, count: usize) -> usize {
    let typed = state.session.auth.input.len();
    state.code_at.min(typed).min(count.saturating_sub(1))
}

fn type_into_cell(state: &mut AppState, event: CellsEvent, count: usize) {
    let at = active_cell(state, count);
    let key = match event {
        CellsEvent::Press(at) => {
            state.code_at = at;
            return;
        }
        CellsEvent::Paste(text) => {
            let code: String = text.chars().filter(char::is_ascii_digit).collect();
            if !code.is_empty() {
                state.code_at = code.len();
                state.dispatch(Action::SetAuthInput(code));
            }
            return;
        }
        CellsEvent::Key(Key::Named(NamedKey::Enter)) => {
            state.dispatch(Action::SubmitAuth);
            return;
        }
        CellsEvent::Key(key) => key,
    };
    let Some(key) = cell_key(&key) else {
        return;
    };
    match key.typed(&state.session.auth.input, at, count) {
        Typed::Code(code, at) => {
            state.code_at = at;
            state.dispatch(Action::SetAuthInput(code));
        }
        Typed::Goes(at) => state.code_at = at,
        Typed::Refused => state.dispatch(Action::ShakeAuthCell(at)),
    }
}
