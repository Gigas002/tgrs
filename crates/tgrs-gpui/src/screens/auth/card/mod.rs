//! Signing in on a card in the middle of the window.

use gpui::{Context, Div, Window, div, prelude::*, px};
use tgrs_app::session::view_model::auth::AuthVm;
use tgrs_gpui_ui::{
    molecules::steps::numbered_steps,
    tokens::{NightPalette, Size},
};

use crate::app::TelegramApp;

impl TelegramApp {
    pub(super) fn sign_in_card(
        &mut self,
        vm: AuthVm,
        cover: Option<Div>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let style = self.settings.theme.sign_in;
        let title = div()
            .text_size(Size::title())
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(NightPalette::sign_in_title())
            .child(vm.title.clone());
        let header = div().flex().items_center().gap(px(8.));
        let header = header.children(Self::back_button(&vm, cx)).child(title);
        let what = if vm.steps.is_empty() {
            div()
                .text_size(Size::body())
                .text_color(NightPalette::sign_in_text())
                .child(vm.hint.clone())
        } else {
            numbered_steps(vm.steps.iter().copied())
        };
        let error = vm.error.clone().map(|error| {
            div()
                .text_size(Size::body())
                .text_color(NightPalette::sign_in_error())
                .child(error)
        });
        let code = self.sign_in_code(&vm).map(|code| code.py(px(8.)));
        let form = self.form(&vm, window, cx);
        let card = div()
            .w(px(style.width()))
            .p(px(28.))
            .rounded(px(14.))
            .bg(NightPalette::surface())
            .border_1()
            .border_color(NightPalette::popover_border())
            .flex()
            .flex_col()
            .gap(px(14.))
            .child(header)
            .child(what)
            .children(error)
            .children(code)
            .children(form);
        let main = self.main_button(&vm, cx);
        let mut others = self.other_buttons(&vm, cx);
        others.extend(self.resend_button(&vm, cx));
        let card = if vm.show_input && !style.wide_buttons {
            let buttons = div().flex().flex_wrap().gap(px(8.));
            card.child(buttons.children(main).children(others))
        } else {
            card.children(main).children(others)
        };
        let notice = div()
            .text_size(Size::small())
            .text_color(NightPalette::text_secondary())
            .child(vm.notice);
        let middle = div()
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .child(card.child(notice));
        let screen = div().flex().flex_col().bg(NightPalette::bg());
        screen.children(cover).child(middle)
    }
}
