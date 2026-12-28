//! The multi-step sign-in screen (welcome, QR code, phone with country picker, codes,
//! password, registration), drawn from the session's [`AuthVm`](tgrs_app::session::view_model::auth::AuthVm).

use rune::{Color, El, ScrollSpec, col, el, row};
use tgrs_app::session::{Action, Input, view_model::auth::CountryPickerVm};
use tgrs_assets::Icon;
use tgrs_rune_ui::{
    atoms::{
        button::{ButtonKind, icon_button, text_button},
        label::{paragraph, strong},
        picture::contain,
        text_box::Look,
    },
    molecules::row::two_line_row,
    tokens::{NightPalette as P, Size},
};

use crate::app::{TelegramApp, run};

/// Width of the card.
const CARD: f32 = 420.0;
/// Width and height of the QR code.
const QR: f32 = 220.0;
/// Maximum height of the searchable country list.
const COUNTRIES_MAX_HEIGHT: f32 = 200.0;

impl TelegramApp {
    pub(crate) fn sign_in(&self) -> El {
        let vm = self.session.auth_vm();
        let mut header = row().items_center().gap(Size::sm());
        if vm.can_go_back {
            header = header.child(
                icon_button(Icon::Back.path(), false)
                    .key("auth-back")
                    .on_press(run(Action::AuthBack)),
            );
        }
        header = header.child(strong(vm.title.clone(), Size::title(), P::text_primary()));

        let mut card = col()
            .key(vm.title)
            .w(CARD)
            .shrink()
            .padding(28.0)
            .gap(14.0)
            .radius(14.0)
            .fill(P::surface())
            .border(1.0, P::popover_border())
            .child(header)
            .child(paragraph(vm.hint, Size::body(), P::text_secondary()));
        if let Some(error) = vm.error {
            card = card.child(paragraph(error, Size::body(), P::danger()));
        }
        if vm.welcome {
            card = card.child(
                text_button(vm.submit, ButtonKind::Primary)
                    .key("auth-start")
                    .on_press(run(Action::AuthStart)),
            );
        }
        if let Some((_, png)) = vm.qr.filter(|(_, png)| !png.is_empty())
            && let Some(code) = self.image(png)
        {
            let code = contain(code.pixels(), QR, QR, 0.0);
            let white = el().padding(10.0).radius(12.0).fill(Color::WHITE);
            card = card.child(white.child(code).self_center());
        }
        if let Some(phone_btn) = vm.phone_button {
            card = card.child(
                text_button(phone_btn, ButtonKind::Plain)
                    .key("auth-phone-btn")
                    .on_press(run(Action::AuthUsePhone)),
            );
        }
        if let Some(country) = vm.country {
            card = self.add_country_picker(card, country);
        }
        if vm.show_input {
            let look = if vm.secret {
                Look::Secret {
                    shown: self.show_secret,
                }
            } else {
                Look::Field
            };
            let field = self.text_box(Input::Auth, vm.placeholder, look).grow(1.0);
            let mut line = row().items_center().gap(4.0).child(field);
            if vm.secret {
                let eye = if self.show_secret {
                    Icon::EyeOff
                } else {
                    Icon::Eye
                };
                line = line.child(
                    icon_button(eye.path(), false)
                        .on_press(|app: &mut Self| app.show_secret = !app.show_secret),
                );
            }
            card = card.child(line);
        }
        if vm.show_secondary {
            let placeholder = vm.secondary_placeholder;
            card = card.child(self.text_box(Input::AuthSecondary, placeholder, Look::Field));
        }
        if vm.show_input {
            let submit = text_button(vm.submit, ButtonKind::Primary).key("submit");
            let mut buttons = row()
                .flex_wrap()
                .gap(Size::sm())
                .child(submit.on_press(run(Action::SubmitAuth)));
            if let Some(qr) = vm.qr_button {
                let button = text_button(qr, ButtonKind::Plain).key("qr");
                buttons = buttons.child(button.on_press(run(Action::UseQrLogin)));
            }
            if let Some(resend) = vm.resend_button {
                let button = text_button(resend, ButtonKind::Quiet).key("resend");
                buttons = buttons.child(button.on_press(run(Action::ResendCode)));
            }
            card = card.child(buttons);
        }
        card = card.child(paragraph(vm.notice, Size::small(), P::text_secondary()));
        col().center().px(16.0).child(card)
    }

    fn add_country_picker(&self, mut card: El, country: CountryPickerVm) -> El {
        card = card.child(
            text_button(country.selected_label, ButtonKind::Plain)
                .key("country-toggle")
                .on_press(run(Action::ToggleAuthCountryPicker)),
        );
        if let Some(formatted) = country.formatted_phone {
            card = card.child(paragraph(formatted, Size::small(), P::accent_text()));
        }
        if !country.open {
            return card;
        }
        card = card.child(self.text_box(
            Input::AuthCountrySearch,
            country.search_placeholder,
            Look::Search,
        ));
        let rows = country.matches.into_iter().map(|c| {
            let subtitle = format!("+{}", c.code);
            let icon_path = c.selected.then(|| Icon::Check.path());
            two_line_row(icon_path, c.name, &subtitle, true)
                .key(c.iso2)
                .on_press(run(Action::PickAuthCountry(c.iso2)))
        });
        let list = col()
            .max_h(COUNTRIES_MAX_HEIGHT)
            .scroll(ScrollSpec::default())
            .children(rows);
        card.child(list)
    }
}
