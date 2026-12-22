//! The sign-in screen (phone, QR code, codes, password, registration), drawn from the
//! session's [`AuthVm`](tgrs_app::session::view_model::auth::AuthVm).

use gpui::{Context, Div, div, img, prelude::*, px};
use tgrs_app::session::Action;
use tgrs_gpui_ui::tokens::NightPalette;

use crate::app::TelegramApp;

fn field() -> Div {
    div()
        .px(px(12.))
        .py(px(8.))
        .rounded(px(8.))
        .bg(NightPalette::surface_elevated())
}

impl TelegramApp {
    pub(crate) fn render_auth_screen(&mut self, cx: &mut Context<Self>) -> Div {
        let vm = self.session.auth_vm();
        self.inputs
            .auth
            .update(cx, |i, cx| i.set_placeholder(vm.placeholder, cx));
        self.inputs
            .auth_secondary
            .update(cx, |i, cx| i.set_placeholder(vm.secondary_placeholder, cx));
        let qr = vm
            .qr
            .as_ref()
            .and_then(|(link, png)| self.qr_image(link, png));

        div()
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .bg(NightPalette::bg())
            .child(
                div()
                    .w(px(420.))
                    .p(px(28.))
                    .rounded(px(14.))
                    .bg(NightPalette::surface())
                    .border_1()
                    .border_color(NightPalette::popover_border())
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(
                        div()
                            .text_lg()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(NightPalette::text_primary())
                            .child(vm.title),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(NightPalette::text_secondary())
                            .child(vm.hint),
                    )
                    .when_some(vm.error, |this, err| {
                        this.child(
                            div()
                                .text_sm()
                                .text_color(NightPalette::danger())
                                .child(err),
                        )
                    })
                    .when_some(qr, |this, qr_img| {
                        this.child(
                            div().flex().justify_center().py(px(8.)).child(
                                div()
                                    .p(px(10.))
                                    .rounded(px(12.))
                                    .bg(NightPalette::on_accent())
                                    .child(img(qr_img).w(px(220.)).h(px(220.))),
                            ),
                        )
                    })
                    .when(vm.show_input, |this| {
                        this.child(field().child(self.inputs.auth.clone()))
                    })
                    .when(vm.show_secondary, |this| {
                        this.child(field().child(self.inputs.auth_secondary.clone()))
                    })
                    .when(vm.show_input, |this| {
                        this.child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .id("auth-continue")
                                        .px(px(16.))
                                        .py(px(8.))
                                        .rounded(px(8.))
                                        .bg(NightPalette::accent())
                                        .hover(|s| s.bg(NightPalette::accent_hover()))
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(NightPalette::on_accent())
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.dispatch(Action::SubmitAuth, cx);
                                        }))
                                        .child(vm.submit),
                                )
                                .when_some(vm.qr_button, |row, label| {
                                    row.child(
                                        div()
                                            .id("auth-qr")
                                            .px(px(14.))
                                            .py(px(8.))
                                            .rounded(px(8.))
                                            .bg(NightPalette::surface_elevated())
                                            .hover(|s| s.bg(NightPalette::surface_hover()))
                                            .text_sm()
                                            .text_color(NightPalette::accent_text())
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.dispatch(Action::UseQrLogin, cx);
                                            }))
                                            .child(label),
                                    )
                                }),
                        )
                    }),
            )
    }
}
