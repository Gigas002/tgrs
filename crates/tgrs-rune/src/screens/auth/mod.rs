//! The screens to sign in with (start page, QR code, phone number with countries, codes,
//! password, registration), drawn from the session's [`AuthVm`]. The theme's `[sign_in]` says
//! where the parts are and which they are; here are those that every layout has.

mod card;
mod page;

use rune::{El, ScrollSpec, col, row};
use tgrs_app::{
    session::{
        Action, Input,
        auth::AuthStep,
        view_model::auth::{AuthVm, CountryPickerVm},
    },
    theme::sign_in::Layout,
};
use tgrs_assets::Icon;
use tgrs_rune_ui::{
    atoms::{
        button::{ButtonKind, icon_button, link, text_button, wide_button},
        label::paragraph,
        text_box::{Look, select},
    },
    icons::icon,
    molecules::{cover::cover, row::two_line_row},
    tokens::{NightPalette as P, Size},
};

use crate::app::{TelegramApp, run};

/// Maximum height of the searchable country list.
const COUNTRIES_MAX_HEIGHT: f32 = 200.0;

impl TelegramApp {
    /// What is shown until somebody is signed in, in a window of this width and height.
    pub(crate) fn sign_in(&self, (width, height): (f32, f32)) -> El {
        let vm = self.session.auth_vm();
        let cover = self.cover(&vm, width);
        match self.settings.theme.sign_in.layout {
            Layout::Card => self.sign_in_card(vm, cover),
            Layout::Page => self.sign_in_page(vm, cover, height),
        }
    }

    /// The top of the start page in a window `width` wide.
    fn cover(&self, vm: &AuthVm, width: f32) -> Option<El> {
        /// Width of the mark.
        const MARK: f32 = 104.0;
        /// What the client is for: people and chats at the left, what they have at the right.
        const ICONS: [[Icon; 4]; 2] = [
            [
                Icon::FolderGroups,
                Icon::Emoji,
                Icon::FolderChannels,
                Icon::Attach,
            ],
            [Icon::Bell, Icon::Lock, Icon::Star, Icon::Topics],
        ];
        let starts = matches!(vm.step, AuthStep::Welcome | AuthStep::Connecting);
        (starts && self.settings.theme.sign_in.cover).then(|| {
            let mark = || icon(Icon::Mark.path(), MARK, P::on_accent());
            let mark = self.logo(MARK).unwrap_or_else(mark);
            cover(width, mark, ICONS.map(|side| side.map(Icon::path)))
        })
    }

    /// To the step before.
    fn back_button(vm: &AuthVm) -> Option<El> {
        let button = || icon_button(Icon::Back.path(), false).key("auth-back");
        let go = run(Action::AuthBack);
        vm.can_go_back.then(|| button().on_press(go))
    }

    /// The button for what the step is there for.
    fn main_button(&self, vm: &AuthVm) -> Option<El> {
        let (key, action) = if vm.welcome {
            ("auth-start", Action::AuthStart)
        } else if vm.show_input {
            ("submit", Action::SubmitAuth)
        } else {
            return None;
        };
        let button = if self.settings.theme.sign_in.wide_buttons {
            wide_button(vm.submit)
        } else {
            text_button(vm.submit, ButtonKind::Primary)
        };
        Some(button.key(key).on_press(run(action)))
    }

    /// What else can be done.
    fn other_buttons(&self, vm: &AuthVm) -> Vec<El> {
        let links = self.settings.theme.sign_in.wide_buttons;
        let button = |label: &'static str, kind, key: &'static str, action| {
            let button = if links {
                link(label).self_center()
            } else {
                text_button(label, kind)
            };
            button.key(key).on_press(run(action))
        };
        let plain = ButtonKind::Plain;
        let phone = |label| button(label, plain, "auth-phone-btn", Action::AuthUsePhone);
        let qr = |label| button(label, plain, "qr", Action::UseQrLogin);
        let resend = |label| button(label, ButtonKind::Quiet, "resend", Action::ResendCode);
        let buttons = [
            vm.phone_button.map(phone),
            vm.qr_button.map(qr),
            vm.resend_button.map(resend),
        ];
        buttons.into_iter().flatten().collect()
    }

    /// Everything to type in or to choose from.
    fn form(&self, vm: &AuthVm) -> Vec<El> {
        let mut form = Vec::new();
        if let Some(country) = &vm.country {
            self.add_country_picker(&mut form, country);
        }
        if let Some(name) = vm.country.as_ref().and_then(|country| country.calling_code) {
            /// Width of the calling code, and of the space after it.
            const CODE: (f32, f32) = (64.0, 11.0);
            let code = self.text_box(Input::AuthCallingCode, name, Look::Short);
            let number = self.text_box(Input::Auth, vm.placeholder, Look::AfterShort);
            let code = col().w(CODE.0).shrink_by(0.0).child(code);
            form.push(row().gap(CODE.1).child(code).child(number.grow(1.0)));
        } else if vm.show_input {
            let look = if vm.secret {
                Look::Secret {
                    shown: self.show_secret,
                }
            } else if vm.example {
                Look::Example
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
            form.push(line);
        }
        if vm.show_secondary {
            let placeholder = vm.secondary_placeholder;
            form.push(self.text_box(Input::AuthSecondary, placeholder, Look::Field));
        }
        form
    }

    fn add_country_picker(&self, form: &mut Vec<El>, country: &CountryPickerVm) {
        let chosen = country.selected_label.clone();
        let button = if country.calling_code.is_some() {
            select(chosen, Icon::Expand.path())
        } else {
            text_button(chosen, ButtonKind::Plain)
        };
        form.push(
            button
                .key("country-toggle")
                .on_press(run(Action::ToggleAuthCountryPicker)),
        );
        if let Some(formatted) = &country.formatted_phone {
            form.push(paragraph(formatted, Size::small(), P::accent_text()));
        }
        if !country.open {
            return;
        }
        form.push(self.text_box(
            Input::AuthCountrySearch,
            country.search_placeholder,
            Look::Search,
        ));
        let rows = country.matches.iter().map(|c| {
            let subtitle = format!("+{}", c.code);
            let icon_path = c.selected.then(|| Icon::Check.path());
            two_line_row(icon_path, c.name, &subtitle, true)
                .key(c.iso2)
                .on_press(run(Action::PickAuthCountry(c.iso2)))
        });
        form.push(
            col()
                .max_h(COUNTRIES_MAX_HEIGHT)
                .scroll(ScrollSpec::default())
                .children(rows),
        );
    }
}
