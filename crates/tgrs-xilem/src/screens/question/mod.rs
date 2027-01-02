//! What is asked in a box over the window before something that can't be undone.

use tgrs_app::session::Action;
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::button::{danger_button, dialog_button},
    molecules::dialog::{checkbox, over_window, question},
};
use xilem::WidgetView;

use super::{Any, act};
use crate::state::AppState;

/// The open question, over the whole window.
pub(super) fn question_box(state: &AppState) -> Option<Any> {
    let theme = state.theme;
    let vm = state.session.question_vm()?;
    let check = vm.check.map(|(label, checked)| {
        let mark = checked.then(|| Icon::Picked.path());
        checkbox(&label, mark, theme, act(Action::CheckQuestion)).boxed()
    });
    let no = dialog_button(t!("question-no"), theme, act(Action::CloseQuestion)).boxed();
    let on_yes = act(Action::AnswerQuestion);
    let yes = if vm.danger {
        danger_button(vm.yes, theme, on_yes).boxed()
    } else {
        dialog_button(vm.yes, theme, on_yes).boxed()
    };
    let card = question(&vm.text, check, vec![no, yes], theme);
    Some(over_window(card, theme, act(Action::CloseQuestion)).boxed())
}

#[cfg(test)]
mod tests;
