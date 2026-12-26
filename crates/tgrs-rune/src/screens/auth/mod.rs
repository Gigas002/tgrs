//! The sign-in screen (phone, QR code, codes, password, registration), drawn from the
//! session's [`AuthVm`](tgrs_app::session::view_model::auth::AuthVm).

use rune::{Color, El, col, el, row};
use tgrs_app::session::{Action, Input};
use tgrs_assets::Icon;
use tgrs_rune_ui::{
    atoms::{
        button::{ButtonKind, icon_button, text_button},
        label::{paragraph, strong},
        picture::contain,
        text_box::Look,
    },
    tokens::{NightPalette as P, Size},
};

use crate::app::{TelegramApp, run};

/// Width of the card.
const CARD: f32 = 420.0;
/// Width and height of the QR code.
const QR: f32 = 220.0;

impl TelegramApp {
    pub(crate) fn sign_in(&self) -> El {
        let vm = self.session.auth_vm();
        let mut card = col()
            .key(vm.title)
            .w(CARD)
            .shrink()
            .padding(28.0)
            .gap(14.0)
            .radius(14.0)
            .fill(P::surface())
            .border(1.0, P::popover_border())
            .child(strong(vm.title, Size::title(), P::text_primary()))
            .child(paragraph(vm.hint, Size::body(), P::text_secondary()));
        if let Some(error) = vm.error {
            card = card.child(paragraph(error, Size::body(), P::danger()));
        }
        if let Some((_, png)) = vm.qr.filter(|(_, png)| !png.is_empty())
            && let Some(code) = self.image(png)
        {
            let code = contain(code.pixels(), QR, QR, 0.0);
            let white = el().padding(10.0).radius(12.0).fill(Color::WHITE);
            card = card.child(white.child(code).self_center());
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
                .gap(Size::sm())
                .child(submit.on_press(run(Action::SubmitAuth)));
            if let Some(qr) = vm.qr_button {
                let button = text_button(qr, ButtonKind::Plain).key("qr");
                buttons = buttons.child(button.on_press(run(Action::UseQrLogin)));
            }
            card = card.child(buttons);
        }
        card = card.child(paragraph(vm.notice, Size::small(), P::text_secondary()));
        col().center().px(16.0).child(card)
    }
}
