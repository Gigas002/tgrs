//! The sign-in screen (phone, QR code, codes, password, registration), drawn from the
//! session's [`AuthVm`](tgrs_app::session::view_model::auth::AuthVm).

use gpui::{Context, Div, Window, div, img, prelude::*, px};
use tgrs_app::session::{Action, Input};
use tgrs_gpui_ui::{
    atoms::{
        button::{ButtonKind, text_button},
        text_box::{sign_in_box, text_box},
    },
    tokens::{NightPalette, Size},
};

use crate::app::TelegramApp;

impl TelegramApp {
    pub(crate) fn render_auth_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let vm = self.session.auth_vm();
        self.set_placeholder(Input::Auth, vm.placeholder, window, cx);
        self.set_placeholder(Input::AuthSecondary, vm.secondary_placeholder, window, cx);
        self.set_auth_secret(vm.secret, window, cx);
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
                            .text_size(Size::title())
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(NightPalette::text_primary())
                            .child(vm.title),
                    )
                    .child(
                        div()
                            .text_size(Size::body())
                            .text_color(NightPalette::text_secondary())
                            .child(vm.hint),
                    )
                    .when_some(vm.error, |this, err| {
                        this.child(
                            div()
                                .text_size(Size::body())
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
                        this.child(sign_in_box(&self.inputs.auth, vm.secret))
                    })
                    .when(vm.show_secondary, |this| {
                        this.child(text_box(&self.inputs.auth_secondary))
                    })
                    .when(vm.show_input, |this| {
                        this.child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(
                                    text_button(
                                        "auth-continue",
                                        vm.submit,
                                        ButtonKind::Primary,
                                        cx,
                                    )
                                    .on_click(cx.listener(
                                        |this, _, _, cx| {
                                            this.dispatch(Action::SubmitAuth, cx);
                                        },
                                    )),
                                )
                                .children(vm.qr_button.map(|label| {
                                    text_button("auth-qr", label, ButtonKind::Plain, cx).on_click(
                                        cx.listener(|this, _, _, cx| {
                                            this.dispatch(Action::UseQrLogin, cx);
                                        }),
                                    )
                                })),
                        )
                    })
                    .child(
                        div()
                            .text_size(Size::small())
                            .text_color(NightPalette::text_secondary())
                            .child(vm.notice),
                    ),
            )
    }
}
