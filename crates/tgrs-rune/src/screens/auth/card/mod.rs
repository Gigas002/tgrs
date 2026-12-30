//! Signing in on a card in the middle of the window.

use rune::{El, col, row};
use tgrs_app::session::view_model::auth::AuthVm;
use tgrs_rune_ui::{
    atoms::label::{paragraph, strong},
    molecules::steps::numbered_steps,
    tokens::{NightPalette as P, Size},
};

use crate::app::TelegramApp;

impl TelegramApp {
    pub(super) fn sign_in_card(&self, vm: AuthVm, cover: Option<El>) -> El {
        let style = &self.settings.theme.sign_in;
        let title = strong(vm.title.clone(), Size::title(), P::sign_in_title());
        let header = row().items_center().gap(Size::sm());
        let header = header.children(Self::back_button(&vm)).child(title);
        let what = if vm.steps.is_empty() {
            paragraph(vm.hint.clone(), Size::body(), P::sign_in_text())
        } else {
            numbered_steps(vm.steps.iter().copied())
        };
        let error = vm.error.clone();
        let mut card = col()
            .key(vm.title.clone())
            .w(style.width())
            .shrink()
            .padding(28.0)
            .gap(14.0)
            .radius(14.0)
            .fill(P::surface())
            .border(1.0, P::popover_border())
            .child(header)
            .child(what)
            .children(error.map(|error| paragraph(error, Size::body(), P::sign_in_error())))
            .children(self.sign_in_code(&vm))
            .children(self.form(&vm));
        let (main, mut others) = (self.main_button(&vm), self.other_buttons(&vm));
        others.extend(self.resend_button(&vm));
        card = if vm.show_input && !style.wide_buttons {
            let buttons = row().flex_wrap().gap(Size::sm());
            card.child(buttons.children(main).children(others))
        } else {
            card.children(main).children(others)
        };
        card = card.child(paragraph(vm.notice, Size::small(), P::text_secondary()));
        let middle = col().center().px(16.0).child(card);
        match cover {
            Some(cover) => col().child(cover).child(middle.w_full().grow(1.0)),
            None => middle,
        }
    }
}
