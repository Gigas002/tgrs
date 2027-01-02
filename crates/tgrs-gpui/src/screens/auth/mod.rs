//! The screens to sign in with (start page, QR code, phone number with countries, codes,
//! password, registration), drawn from the session's [`AuthVm`]. The theme's `[sign_in]` says
//! where the parts are and which they are; here are those that every layout has.

mod card;
mod cells;
mod countries;
mod page;
pub(crate) mod turning;

use gpui::{AnyElement, Context, Div, Pixels, Stateful, Window, div, prelude::*, px};
use gpui_component::button::Button;
use tgrs_app::{
    session::{
        Action, Input, Open,
        overlay::SettingsPage,
        view_model::auth::{AuthVm, CountryPickerVm},
    },
    theme::sign_in::Layout,
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{
        button::{ButtonKind, icon, icon_button, link, text_button, wide_button},
        text_box::{Look, select},
    },
    molecules::{cover::cover, dialog::dialog_button},
    tokens::{NightPalette, Size},
};
use tgrs_i18n::t;

use crate::app::TelegramApp;

impl TelegramApp {
    /// What is shown until somebody is signed in.
    pub(crate) fn render_auth_screen(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let vm = self.session.auth_vm();
        self.set_auth_secret(vm.secret, window, cx);
        let size = window.viewport_size();
        let turned = self.turned(window);
        let settings = self.settings_button(&vm, cx);
        let screen = match self.settings.theme.sign_in.layout {
            Layout::Card => {
                let cover = self.cover(&vm, size.width);
                self.sign_in_card(vm, cover, window, cx)
            }
            Layout::Page => self.sign_in_page(vm, turned, size, window, cx),
        };
        screen.relative().flex_1().min_h_0().children(settings)
    }

    /// The button at the top right for what can be set without an account.
    fn settings_button(&self, vm: &AuthVm, cx: &mut Context<Self>) -> Option<Div> {
        /// From the edges of the window.
        const SPACE: f32 = 10.0;

        let is_first = vm.welcome || vm.connecting;
        (self.settings.theme.sign_in.settings && !is_first).then(|| {
            let button = dialog_button("auth-settings", t!("drawer-settings").to_uppercase(), cx);
            let button = button.on_click(cx.listener(|this, _, _, cx| {
                this.dispatch(Action::Open(Open::Settings(SettingsPage::SignedOut)), cx);
            }));
            let place = div().absolute().top(px(SPACE)).right(px(SPACE));
            place.child(button)
        })
    }

    /// The top of the start page in a window `width` wide.
    fn cover(&self, vm: &AuthVm, width: Pixels) -> Option<Div> {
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
        let style = &self.settings.theme.sign_in;
        // Whoever only waits for the connection there is signed in
        let starts = vm.welcome || (vm.connecting && !style.start_at_once);
        (starts && style.cover).then(|| {
            let own = || icon(Icon::Mark.path(), MARK, NightPalette::on_accent());
            let mark = self.logo(MARK);
            let mark = mark.unwrap_or_else(|| own().into_any_element());
            cover(width, mark, ICONS.map(|side| side.map(Icon::path)))
        })
    }

    /// The code to sign in with, or the plate that waits for it.
    fn sign_in_code(&mut self, vm: &AuthVm) -> Option<Stateful<Div>> {
        (vm.qr.is_some() || vm.qr_waits).then(|| self.qr_code(vm.qr.as_ref()))
    }

    /// To the step before.
    fn back_button(vm: &AuthVm, cx: &mut Context<Self>) -> Option<Button> {
        vm.can_go_back.then(|| {
            icon_button("auth-back", Icon::Back.path(), false, cx).on_click(cx.listener(
                |this, _, _, cx| {
                    this.dispatch(Action::AuthBack, cx);
                },
            ))
        })
    }

    /// The button for what the step is there for.
    fn main_button(&self, vm: &AuthVm, cx: &mut Context<Self>) -> Option<Button> {
        let (id, action) = if vm.welcome {
            ("auth-start", Action::AuthStart)
        } else if vm.show_input {
            ("auth-continue", Action::SubmitAuth)
        } else {
            return None;
        };
        let button = if self.settings.theme.sign_in.wide_buttons {
            wide_button(id, vm.submit, cx)
        } else {
            text_button(id, vm.submit, ButtonKind::Primary, cx)
        };
        Some(button.on_click(cx.listener(move |this, _, _, cx| {
            this.dispatch(action.clone(), cx);
        })))
    }

    /// What else can be done.
    fn other_buttons(&self, vm: &AuthVm, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let phone = ("auth-use-phone", vm.phone_button, Action::AuthUsePhone);
        let qr = ("auth-qr", vm.qr_button, Action::UseQrLogin);
        let mut buttons = Vec::new();
        for (id, label, action) in [phone, qr] {
            let kind = ButtonKind::Plain;
            buttons.extend(label.map(|label| self.other_button(id, label, kind, action, cx)));
        }
        buttons
    }

    /// The button to get a code another way.
    fn resend_button(&self, vm: &AuthVm, cx: &mut Context<Self>) -> Option<AnyElement> {
        let (label, kind) = (vm.resend_button?, ButtonKind::Quiet);
        Some(self.other_button("auth-resend", label, kind, Action::ResendCode, cx))
    }

    /// A button that isn't the main one, which is a link in some themes.
    fn other_button(
        &self,
        id: &'static str,
        label: &'static str,
        kind: ButtonKind,
        action: Action,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let run = cx.listener(move |this, _, _, cx| this.dispatch(action.clone(), cx));
        if self.settings.theme.sign_in.wide_buttons {
            let link = link(id, label, cx).on_click(run);
            div().flex().justify_center().child(link).into_any_element()
        } else {
            let button = text_button(id, label, kind, cx).on_click(run);
            button.into_any_element()
        }
    }

    /// Everything to type in or to choose from.
    fn form(
        &mut self,
        vm: &AuthVm,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut form = Vec::new();
        if let Some(country) = &vm.country {
            self.add_country_picker(&mut form, country, window, cx);
        }
        if let Some(name) = vm.country.as_ref().and_then(|country| country.calling_code) {
            /// Width of the calling code, and of the space after it.
            const CODE: (f32, f32) = (64.0, 11.0);
            let code = self.text_box(Input::AuthCallingCode, name, Look::Short, window, cx);
            let number = self.text_box(Input::Auth, vm.placeholder, Look::AfterShort, window, cx);
            let line = div().flex().gap(px(CODE.1));
            let code = div().w(px(CODE.0)).flex_shrink_0().children(code);
            let number = div().flex_1().min_w_0().children(number);
            form.push(line.child(code).child(number).into_any_element());
        } else if let Some(cells) = &vm.cells {
            form.push(self.code_cells(cells, &vm.title, window, cx));
        } else if vm.show_input {
            let look = if vm.secret {
                Look::Secret {
                    reveal: self.settings.theme.forms.reveal,
                }
            } else if vm.example {
                Look::Example
            } else {
                Look::Field
            };
            let field = self.text_box(Input::Auth, vm.placeholder, look, window, cx);
            form.extend(field.map(IntoElement::into_any_element));
        }
        if vm.show_secondary {
            let purpose = vm.secondary_placeholder;
            let field = self.text_box(Input::AuthSecondary, purpose, Look::Field, window, cx);
            form.extend(field.map(IntoElement::into_any_element));
        }
        form
    }

    fn add_country_picker(
        &mut self,
        form: &mut Vec<AnyElement>,
        country: &CountryPickerVm,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let chosen = country.selected_label.clone();
        let toggle = cx.listener(|this, _, _, cx| {
            this.dispatch(Action::ToggleAuthCountryPicker, cx);
        });
        let button = if country.calling_code.is_some() {
            let field = select("auth-country-toggle", chosen, Icon::Expand.path());
            field.on_click(toggle).into_any_element()
        } else {
            let button = text_button("auth-country-toggle", chosen, ButtonKind::Plain, cx);
            button.on_click(toggle).into_any_element()
        };
        let formatted = country.formatted_phone.clone().map(|formatted| {
            div()
                .text_size(Size::small())
                .text_color(NightPalette::accent_text())
                .child(formatted)
        });
        let picker = div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(button)
            .children(formatted)
            .children(self.country_list(country, window, cx));
        form.push(picker.into_any_element());
    }
}
