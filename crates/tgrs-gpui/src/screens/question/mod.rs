//! What is asked in a box over the window before something that can't be undone.

use gpui::{AnyElement, Context, FocusHandle, Window, deferred, prelude::*};
use tgrs_app::session::Action;
use tgrs_assets::Icon;
use tgrs_gpui_ui::molecules::dialog::{
    Answer, checkbox, danger_button, dialog_button, over_window, question,
};
use tgrs_i18n::t;

use crate::{
    app::{TelegramApp, run},
    screens::on_click,
};

/// The open question.
pub(crate) struct Asked {
    /// It has the focus while it is open.
    focus: FocusHandle,
    /// What had it before.
    before: Option<FocusHandle>,
}

impl TelegramApp {
    /// Gives the focus to a question that is new, and back when it is closed.
    pub(crate) fn follow_question(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match (&self.session.question, self.asked.take()) {
            (Some(_), None) => {
                let (focus, before) = (cx.focus_handle(), window.focused(cx));
                window.focus(&focus, cx);
                self.asked = Some(Asked { focus, before });
            }
            (None, Some(asked)) => {
                if let Some(before) = asked.before {
                    window.focus(&before, cx);
                }
            }
            (_, asked) => self.asked = asked,
        }
    }

    /// Does what a key is for in the question.
    fn answer(&mut self, answer: &Answer, _: &mut Window, cx: &mut Context<Self>) {
        match answer {
            Answer::Yes => self.dispatch(Action::AnswerQuestion, cx),
            Answer::Check => self.dispatch(Action::CheckQuestion, cx),
            Answer::Nothing => {}
        }
    }

    pub(crate) fn render_question(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let vm = self.session.question_vm()?;
        let asked = self.asked.as_ref()?;
        let check = vm.check.map(|(label, checked)| {
            let mark = checked.then(|| Icon::Picked.path());
            let check = checkbox("question-check", &label, mark);
            on_click(check, Action::CheckQuestion, cx)
        });
        let no = dialog_button("question-no", t!("question-no"), cx)
            .on_click(run(Action::CloseQuestion, cx));
        let yes = if vm.danger {
            danger_button("question-yes", vm.yes, cx)
        } else {
            dialog_button("question-yes", vm.yes, cx)
        };
        let yes = yes.on_click(run(Action::AnswerQuestion, cx));
        let card = question(&vm.text, check, [no, yes])
            .track_focus(&asked.focus)
            .on_action(cx.listener(Self::answer))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                this.dispatch(Action::CloseQuestion, cx);
            }));
        let layer = over_window("question-layer", card);
        // Over the menus
        Some(deferred(layer).priority(5).into_any_element())
    }
}
