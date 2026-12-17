//! Authentication screen (phone, QR code, code, 2FA password, registration).

use gpui::{Context, Div, div, img, prelude::*, px, rgb};
use tgrs_gpui_ui::tokens::NightPalette;

use crate::{
    app::TelegramApp,
    state::{AuthAnswer, AuthPrompt, GuiCommand},
};

impl TelegramApp {
    pub(crate) fn render_auth_screen(&mut self, cx: &mut Context<Self>) -> Div {
        let (title, hint, show_qr_btn, show_secondary) = match &self.auth {
            AuthPrompt::Connecting => (
                "Connecting to Telegram…",
                "Initializing TDLib session",
                false,
                false,
            ),
            AuthPrompt::Login => (
                "Sign in to Telegram",
                "Enter your phone number with country code, or sign in with QR code.",
                true,
                false,
            ),
            AuthPrompt::QrCode { .. } => (
                "Scan QR Code",
                "Open Telegram on your phone → Settings → Devices → Link Desktop Device.",
                false,
                false,
            ),
            AuthPrompt::Code => (
                "Verification Code",
                "Enter the login code sent by Telegram.",
                false,
                false,
            ),
            AuthPrompt::EmailAddress => {
                ("Email Address", "Enter your email address.", false, false)
            }
            AuthPrompt::EmailCode => (
                "Email Code",
                "Enter the code sent to your email.",
                false,
                false,
            ),
            AuthPrompt::Password => (
                "Two-Step Verification",
                "Enter your Telegram cloud password.",
                false,
                false,
            ),
            AuthPrompt::Registration => (
                "Create Account",
                "Enter your first name (and optional last name).",
                false,
                true,
            ),
            AuthPrompt::Ready => ("Ready", "", false, false),
        };

        let is_connecting = self.auth == AuthPrompt::Connecting;
        let is_qr = matches!(self.auth, AuthPrompt::QrCode { .. });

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
                            .child(title),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(NightPalette::text_secondary())
                            .child(hint),
                    )
                    .when_some(self.auth_error.clone(), |this, err| {
                        this.child(
                            div()
                                .text_sm()
                                .text_color(NightPalette::danger())
                                .child(err),
                        )
                    })
                    .when_some(self.qr_image.clone(), |this, qr_img| {
                        this.child(
                            div().flex().justify_center().py(px(8.)).child(
                                div()
                                    .p(px(10.))
                                    .rounded(px(12.))
                                    .bg(rgb(0xFFFFFF))
                                    .child(img(qr_img).w(px(220.)).h(px(220.))),
                            ),
                        )
                    })
                    .when(!is_connecting && !is_qr, |this| {
                        this.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(px(8.))
                                .bg(NightPalette::surface_elevated())
                                .child(self.auth_input.clone()),
                        )
                    })
                    .when(show_secondary, |this| {
                        this.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(px(8.))
                                .bg(NightPalette::surface_elevated())
                                .child(self.auth_input_secondary.clone()),
                        )
                    })
                    .when(!is_connecting && !is_qr, |this| {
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
                                        .hover(|s| s.bg(rgb(0x5E94CE)))
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(rgb(0xFFFFFF))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.submit_auth(cx);
                                        }))
                                        .child("Continue"),
                                )
                                .when(show_qr_btn, |row| {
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
                                            .on_click(cx.listener(|this, _, _, _| {
                                                this.send(GuiCommand::Auth(AuthAnswer::QrCode));
                                            }))
                                            .child("Log in with QR Code"),
                                    )
                                }),
                        )
                    }),
            )
    }
}
