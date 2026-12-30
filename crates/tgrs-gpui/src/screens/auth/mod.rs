//! The multi-step sign-in screen (welcome, QR code, phone with country picker, codes,
//! password, registration), drawn from the session's [`AuthVm`](tgrs_app::session::view_model::auth::AuthVm).

use gpui::{Context, Div, Window, div, prelude::*, px};
use gpui_component::scroll::ScrollableElement;
use tgrs_app::session::{Action, Input, view_model::auth::CountryPickerVm};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{
        button::{ButtonKind, icon, icon_button, text_button},
        text_box::{Look, search_box},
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
        if let Some(country) = &vm.country {
            self.set_placeholder(
                Input::AuthCountrySearch,
                country.search_placeholder,
                window,
                cx,
            );
        }
        self.set_auth_secret(vm.secret, window, cx);
        let look = if vm.secret {
            Look::Secret {
                reveal: self.settings.theme.forms.reveal,
            }
        } else if vm.example {
            Look::Example
        } else {
            Look::Field
        };
        let mut field = |shown: bool, input, purpose, look| {
            let field = shown.then(|| self.text_box(input, purpose, look, window, cx));
            field.flatten()
        };
        let fields = [
            field(vm.show_input, Input::Auth, vm.placeholder, look),
            field(
                vm.show_secondary,
                Input::AuthSecondary,
                vm.secondary_placeholder,
                Look::Field,
            ),
        ];
        let shows_qr = vm.qr.is_some() || vm.qr_waits;
        let qr = shows_qr.then(|| self.qr_code(vm.qr.as_ref()).py(px(8.)));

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
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .when(vm.can_go_back, |this| {
                                this.child(
                                    icon_button("auth-back", Icon::Back.path(), false, cx)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.dispatch(Action::AuthBack, cx);
                                        })),
                                )
                            })
                            .child(
                                div()
                                    .text_size(Size::title())
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(NightPalette::text_primary())
                                    .child(vm.title),
                            ),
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
                    .when(vm.welcome, |this| {
                        this.child(
                            text_button("auth-start", vm.submit, ButtonKind::Primary, cx).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.dispatch(Action::AuthStart, cx);
                                }),
                            ),
                        )
                    })
                    .children(qr)
                    .when_some(vm.phone_button, |this, label| {
                        this.child(
                            text_button("auth-use-phone", label, ButtonKind::Plain, cx).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.dispatch(Action::AuthUsePhone, cx);
                                }),
                            ),
                        )
                    })
                    .when_some(vm.country, |this, country| {
                        this.child(self.render_country_picker(country, cx))
                    })
                    .children(fields.into_iter().flatten())
                    .when(vm.show_input, |this| {
                        this.child(
                            div()
                                .flex()
                                .flex_wrap()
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
                                }))
                                .children(vm.resend_button.map(|label| {
                                    text_button("auth-resend", label, ButtonKind::Quiet, cx)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.dispatch(Action::ResendCode, cx);
                                        }))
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

    fn render_country_picker(&self, country: CountryPickerVm, cx: &mut Context<Self>) -> Div {
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(
                text_button(
                    "auth-country-toggle",
                    country.selected_label,
                    ButtonKind::Plain,
                    cx,
                )
                .on_click(cx.listener(|this, _, _, cx| {
                    this.dispatch(Action::ToggleAuthCountryPicker, cx);
                })),
            )
            .when_some(country.formatted_phone, |this, formatted| {
                this.child(
                    div()
                        .text_size(Size::small())
                        .text_color(NightPalette::accent_text())
                        .child(formatted),
                )
            })
            .when(country.open, |this| {
                this.child(search_box(&self.inputs.auth_country_search))
                    .child(
                        div()
                            .id("auth-country-list")
                            .max_h(px(200.))
                            .overflow_y_scrollbar()
                            .flex()
                            .flex_col()
                            .gap(px(2.))
                            .children(country.matches.into_iter().enumerate().map(|(idx, row)| {
                                let iso2 = row.iso2;
                                div()
                                    .id(("auth-country", idx))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .px(px(10.))
                                    .py(px(6.))
                                    .rounded(Size::radius())
                                    .cursor_pointer()
                                    .hover(|s| s.bg(NightPalette::surface_hover()))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.dispatch(Action::PickAuthCountry(iso2), cx);
                                    }))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap(px(6.))
                                            .children(row.selected.then(|| {
                                                icon(
                                                    Icon::Check.path(),
                                                    14.0,
                                                    NightPalette::accent_text(),
                                                )
                                            }))
                                            .child(
                                                div()
                                                    .text_size(Size::body())
                                                    .text_color(NightPalette::text_primary())
                                                    .child(row.name),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .text_size(Size::small())
                                            .text_color(NightPalette::text_secondary())
                                            .child(format!("+{}", row.code)),
                                    )
                            })),
                    )
            })
    }
}
