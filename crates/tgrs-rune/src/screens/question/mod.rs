//! What is asked in a box over the window before something that can't be undone.

use rune::El;
use tgrs_app::session::Action;
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_rune_ui::molecules::dialog::{
    checkbox, danger_button, dialog_button, over_window, question,
};

use crate::app::{TelegramApp, run};

/// The key of the button that says no.
pub(crate) const NO: &str = "question-no";

impl TelegramApp {
    pub(crate) fn question(&self) -> Option<El> {
        let vm = self.session.question_vm()?;
        let check = vm.check.map(|(label, checked)| {
            let mark = checked.then(|| Icon::Picked.path());
            let check = checkbox(label, mark).role("checkbox").checked(checked);
            check
                .key("question-check")
                .on_press(run(Action::CheckQuestion))
        });
        let no = dialog_button(t!("question-no"))
            .key(NO)
            .on_press(run(Action::CloseQuestion));
        let yes = if vm.danger {
            danger_button(vm.yes)
        } else {
            dialog_button(vm.yes)
        };
        let yes = yes
            .key("question-yes")
            .on_press(run(Action::AnswerQuestion));
        let card = question(vm.text, check, [no, yes])
            .key("question")
            .modal(true, |app: &mut Self| app.dispatch(Action::CloseQuestion));
        Some(over_window(card).key("question-layer"))
    }
}

#[cfg(test)]
mod tests;
