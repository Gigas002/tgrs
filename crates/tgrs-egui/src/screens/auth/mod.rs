//! The multi-step sign-in screen (welcome, QR code, phone with country picker, codes,
//! password, registration), drawn from the session's [`AuthVm`].

use egui::{
    Align, CentralPanel, Color32, Frame, ImageSource, Layout, Margin, ScrollArea, Sense, Stroke,
    Ui, Vec2,
};
use tgrs_app::session::{
    Action, Input,
    view_model::auth::{AuthVm, CountryPickerVm},
};
use tgrs_assets::Icon;
use tgrs_egui_ui::{
    atoms::{
        button::{ButtonKind, icon_button, text_button},
        label::{label, strong, text},
        picture::paint_contain,
        text_box::Look,
    },
    molecules::row::two_line_row,
    tokens::{NightPalette as P, Size},
};

use crate::app::TelegramApp;

/// Width of the card.
const CARD: f32 = 420.0;
/// Width and height of the QR code.
const QR: f32 = 220.0;
/// Maximum height of the searchable country list.
const COUNTRIES_MAX_HEIGHT: f32 = 200.0;

impl TelegramApp {
    pub(crate) fn sign_in(&mut self, ui: &mut Ui) {
        let vm = self.session.auth_vm();
        CentralPanel::default()
            .frame(Frame::new().fill(P::bg()))
            .show(ui, |ui| {
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    ui.add_space((ui.available_height() * 0.14).min(140.0));
                    Frame::new()
                        .fill(P::surface())
                        .stroke(Stroke::new(1.0, P::popover_border()))
                        .corner_radius(14.0)
                        .inner_margin(Margin::same(28))
                        .show(ui, |ui| {
                            ui.set_width(CARD - 56.0);
                            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                self.sign_in_card(ui, vm);
                            });
                        });
                });
            });
    }

    fn sign_in_card(&mut self, ui: &mut Ui, vm: AuthVm) {
        ui.spacing_mut().item_spacing.y = 14.0;
        ui.horizontal(|ui| {
            if vm.can_go_back && icon_button(ui, Icon::Back.path(), false).clicked() {
                self.out.push(Action::AuthBack);
            }
            label(ui, strong(&vm.title, Size::title(), P::text_primary()));
        });
        label(ui, text(&vm.hint, Size::body(), P::text_secondary()));
        if let Some(error) = vm.error {
            label(ui, text(error, Size::body(), P::danger()));
        }
        if vm.welcome && text_button(ui, vm.submit, ButtonKind::Primary).clicked() {
            self.out.push(Action::AuthStart);
        }
        if let Some((link, png)) = vm.qr.filter(|(_, png)| !png.is_empty()) {
            ui.vertical_centered(|ui| {
                let (rect, _) = ui.allocate_exact_size(Vec2::splat(QR + 20.0), Sense::hover());
                ui.painter().rect_filled(rect, 12.0, Color32::WHITE);
                let source = ImageSource::Bytes {
                    uri: format!("bytes://qr/{link}").into(),
                    bytes: png.into(),
                };
                paint_contain(ui, rect.shrink(10.0), source, 0.0);
            });
        }
        if let Some(phone_btn) = vm.phone_button
            && text_button(ui, phone_btn, ButtonKind::Plain).clicked()
        {
            self.out.push(Action::AuthUsePhone);
        }
        if let Some(country) = vm.country {
            self.country_picker(ui, country);
        }
        if vm.show_input {
            let value = self.session.auth.input.clone();
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if vm.secret {
                        let eye = if self.show_secret {
                            Icon::EyeOff
                        } else {
                            Icon::Eye
                        };
                        if icon_button(ui, eye.path(), false).clicked() {
                            self.show_secret = !self.show_secret;
                        }
                    }
                    let look = if vm.secret && !self.show_secret {
                        Look::Secret
                    } else {
                        Look::Field
                    };
                    self.text_box(ui, Input::Auth, &value, vm.placeholder, look);
                });
            });
        }
        if vm.show_secondary {
            let value = self.session.auth.secondary.clone();
            let placeholder = vm.secondary_placeholder;
            self.text_box(ui, Input::AuthSecondary, &value, placeholder, Look::Field);
        }
        if vm.show_input {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = Size::sm();
                if text_button(ui, vm.submit, ButtonKind::Primary).clicked() {
                    self.out.push(Action::SubmitAuth);
                }
                if let Some(qr) = vm.qr_button
                    && text_button(ui, qr, ButtonKind::Plain).clicked()
                {
                    self.out.push(Action::UseQrLogin);
                }
                if let Some(resend) = vm.resend_button
                    && text_button(ui, resend, ButtonKind::Quiet).clicked()
                {
                    self.out.push(Action::ResendCode);
                }
            });
        }
        label(ui, text(vm.notice, Size::small(), P::text_secondary()));
    }

    fn country_picker(&mut self, ui: &mut Ui, country: CountryPickerVm) {
        if text_button(ui, &country.selected_label, ButtonKind::Plain).clicked() {
            self.out.push(Action::ToggleAuthCountryPicker);
        }
        if let Some(formatted) = country.formatted_phone {
            label(ui, text(formatted, Size::small(), P::accent_text()));
        }
        if !country.open {
            return;
        }
        let query = self.session.auth.country_query.clone();
        self.text_box(
            ui,
            Input::AuthCountrySearch,
            &query,
            country.search_placeholder,
            Look::Search,
        );
        ScrollArea::vertical()
            .id_salt("auth-country-list")
            .max_height(COUNTRIES_MAX_HEIGHT)
            .show(ui, |ui| {
                for row in country.matches {
                    let subtitle = format!("+{}", row.code);
                    let icon_path = row.selected.then(|| Icon::Check.path());
                    if two_line_row(ui, icon_path, row.name, &subtitle, true).clicked() {
                        self.out.push(Action::PickAuthCountry(row.iso2));
                    }
                }
            });
    }
}
