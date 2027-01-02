//! A code that is typed into cells: they have the focus themselves, and one of them is the one
//! that the next digit goes to.

use gpui::{
    AnyElement, Context, KeyDownEvent, Keystroke, MouseButton, Role, Window, div, prelude::*,
};
use tgrs_app::session::{
    Action,
    auth::cells::{CellKey, Typed},
    view_model::auth::CellsVm,
};
use tgrs_gpui_ui::molecules::cells::{Cell, cells};

use crate::app::TelegramApp;

#[cfg(test)]
mod tests;

/// What `key` means in cells, if anything.
fn cell_key(key: &Keystroke) -> Option<CellKey<'_>> {
    let mods = key.modifiers;
    if mods.control || mods.alt || mods.platform || mods.function {
        return None;
    }
    Some(match key.key.as_str() {
        "right" | "down" => CellKey::Next,
        "left" | "up" => CellKey::Before,
        "home" | "pageup" => CellKey::First,
        "end" | "pagedown" => CellKey::Last,
        "delete" => CellKey::Delete,
        "backspace" => CellKey::Backspace,
        "enter" | "tab" | "escape" => return None,
        _ => CellKey::Text(key.key_char.as_deref()?),
    })
}

impl TelegramApp {
    /// The cells of a code called `name`, instead of a text box for it.
    pub(super) fn code_cells(
        &self,
        vm: &CellsVm,
        name: &str,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let count = vm.count;
        let focus = &self.code_focus;
        let active = focus.is_focused(window).then(|| self.active_cell(count));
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
        let every = cells(every, |at, cell| {
            let press = cx.listener(move |this, _, window, cx| {
                this.code_at = at;
                window.focus(&this.code_focus, cx);
                cx.notify();
            });
            cell.on_mouse_down(MouseButton::Left, press)
                .into_any_element()
        });
        div()
            .id("auth-code")
            .role(Role::TextInput)
            .aria_label(name.to_owned())
            .track_focus(focus)
            .on_key_down(cx.listener(move |this, event: &KeyDownEvent, _, cx| {
                if this.type_into_cell(&event.keystroke, count, cx) {
                    cx.stop_propagation();
                }
            }))
            .child(every)
            .into_any_element()
    }

    /// The cell that the next digit goes to.
    fn active_cell(&self, count: usize) -> usize {
        let typed = self.session.auth.input.len();
        self.code_at.min(typed).min(count.saturating_sub(1))
    }

    /// Whether `key` did something.
    fn type_into_cell(&mut self, key: &Keystroke, count: usize, cx: &mut Context<Self>) -> bool {
        let pastes = key.modifiers.secondary(cx) && key.key == "v"
            || key.modifiers.shift && key.key == "insert";
        if pastes {
            let pasted = cx.read_from_clipboard().and_then(|pasted| pasted.text());
            let code: String = pasted
                .unwrap_or_default()
                .chars()
                .filter(char::is_ascii_digit)
                .collect();
            if !code.is_empty() {
                self.code_at = code.len();
                self.dispatch(Action::SetAuthInput(code), cx);
            }
            return true;
        }
        if key.key == "enter" {
            self.dispatch(Action::SubmitAuth, cx);
            return true;
        }
        let Some(key) = cell_key(key) else {
            return false;
        };
        let at = self.active_cell(count);
        match key.typed(&self.session.auth.input, at, count) {
            Typed::Code(code, at) => {
                self.code_at = at;
                self.dispatch(Action::SetAuthInput(code), cx);
            }
            Typed::Goes(at) => {
                self.code_at = at;
                cx.notify();
            }
            Typed::Refused => self.dispatch(Action::ShakeAuthCell(at), cx),
        }
        true
    }
}
