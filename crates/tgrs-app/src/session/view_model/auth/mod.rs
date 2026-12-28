//! The sign-in screen.

use tgrs_core::countries;
use tgrs_i18n::t;

use crate::{
    bridge::AuthPrompt,
    session::{Session, auth::AuthStep},
};

/// One selectable country row inside the phone-number country picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryRowVm {
    /// Two-letter ISO code (`"US"`).
    pub iso2: &'static str,
    /// Display name (`"USA"`).
    pub name: &'static str,
    /// Calling code without `+` (`"1"`).
    pub code: &'static str,
    /// Currently selected.
    pub selected: bool,
}

/// Country selector and phone formatting preview shown on the Phone step.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountryPickerVm {
    /// Label on the selector button (e.g. `"USA (+1)"` or `"Choose country"`).
    pub selected_label: String,
    /// Formatted phone preview (`"+1 555 123 4567"`), if digits are entered.
    pub formatted_phone: Option<String>,
    /// Whether the searchable list is expanded.
    pub open: bool,
    /// Placeholder for the search box.
    pub search_placeholder: &'static str,
    /// Matching countries when `open` is true.
    pub matches: Vec<CountryRowVm>,
}

/// The sign-in screen as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthVm {
    /// The heading.
    pub title: String,
    /// What to do.
    pub hint: String,
    /// The last error.
    pub error: Option<String>,
    /// Whether a Back button is shown to return to the previous step.
    pub can_go_back: bool,
    /// Whether this is the Welcome landing step (primary CTA starts sign-in).
    pub welcome: bool,
    /// Show the text field (and the submit button).
    pub show_input: bool,
    /// The field holds a secret (the password).
    pub secret: bool,
    /// The field's placeholder.
    pub placeholder: &'static str,
    /// Show the second field (the last name).
    pub show_secondary: bool,
    /// The second field's placeholder.
    pub secondary_placeholder: &'static str,
    /// The submit button (or primary CTA on Welcome).
    pub submit: &'static str,
    /// Offer QR-code sign-in, with this label.
    pub qr_button: Option<&'static str>,
    /// Offer phone-number sign-in from the QR screen, with this label.
    pub phone_button: Option<&'static str>,
    /// Offer resending the verification code via SMS.
    pub resend_button: Option<&'static str>,
    /// The QR code: the `tg://login` link and its PNG.
    pub qr: Option<(String, Vec<u8>)>,
    /// Country selector and formatted phone preview (Phone step only).
    pub country: Option<CountryPickerVm>,
    /// Still connecting: show a spinner, no form.
    pub connecting: bool,
    /// Unofficial client notice and account recovery address shown on the login screen.
    pub notice: &'static str,
}

impl Session {
    /// The sign-in screen as drawn.
    pub fn auth_vm(&self) -> AuthVm {
        let step = self.auth.step();
        let details = &self.auth.details;
        let (title, hint) = match step {
            AuthStep::Connecting => (
                t!("auth-connecting").to_owned(),
                t!("auth-connecting-hint").to_owned(),
            ),
            AuthStep::Welcome => (
                t!("auth-welcome-title").to_owned(),
                t!("auth-welcome-hint").to_owned(),
            ),
            AuthStep::Phone => (
                t!("auth-phone").to_owned(),
                t!("auth-phone-hint").to_owned(),
            ),
            AuthStep::Qr => (t!("auth-qr").to_owned(), t!("auth-qr-hint").to_owned()),
            AuthStep::Code => {
                let phone = self.auth.formatted_phone().or_else(|| {
                    (!self.auth.last_phone.is_empty()).then(|| self.auth.last_phone.clone())
                });
                let length = details.code.as_ref().map_or(0, |c| c.length);
                let hint = match (phone, length) {
                    (Some(phone), n) if n > 0 => {
                        t!("auth-code-hint-length", length = n, phone = phone)
                    }
                    (Some(phone), _) => t!("auth-code-hint-phone", phone = phone),
                    _ => t!("auth-code-hint").to_owned(),
                };
                (t!("auth-code").to_owned(), hint)
            }
            AuthStep::EmailAddress => (
                t!("auth-email").to_owned(),
                t!("auth-email-hint").to_owned(),
            ),
            AuthStep::EmailCode => (
                t!("auth-email-code").to_owned(),
                t!("auth-email-code-hint").to_owned(),
            ),
            AuthStep::Password => {
                let hint = match details.password_hint.as_deref().filter(|h| !h.is_empty()) {
                    Some(hint) => t!("auth-two-step-hint-with", hint = hint),
                    None => t!("auth-two-step-hint").to_owned(),
                };
                (t!("auth-two-step").to_owned(), hint)
            }
            AuthStep::Registration => (
                t!("auth-register").to_owned(),
                t!("auth-register-hint").to_owned(),
            ),
            AuthStep::Ready => (t!("auth-ready").to_owned(), String::new()),
        };

        let show_input = matches!(
            step,
            AuthStep::Phone
                | AuthStep::Code
                | AuthStep::EmailAddress
                | AuthStep::EmailCode
                | AuthStep::Password
                | AuthStep::Registration
        );
        let placeholder = match step {
            AuthStep::Phone => "+1 555 123 4567",
            AuthStep::Code | AuthStep::EmailCode => "12345",
            AuthStep::EmailAddress => "name@example.com",
            AuthStep::Password => t!("auth-password"),
            AuthStep::Registration => t!("auth-first-name"),
            _ => t!("auth-placeholder"),
        };

        let country = (step == AuthStep::Phone).then(|| {
            let selected = self.auth.country();
            let selected_label = match selected {
                Some(c) => format!("{} (+{})", c.name, c.code),
                None => t!("auth-country-none").to_owned(),
            };
            let matches = if self.auth.country_picker_open {
                countries::search(&self.auth.country_query, selected)
                    .into_iter()
                    .map(|c| CountryRowVm {
                        iso2: c.iso2,
                        name: c.name,
                        code: c.code,
                        selected: Some(c) == selected,
                    })
                    .collect()
            } else {
                Vec::new()
            };
            CountryPickerVm {
                selected_label,
                formatted_phone: self.auth.formatted_phone(),
                open: self.auth.country_picker_open,
                search_placeholder: t!("auth-country-search"),
                matches,
            }
        });

        let qr = if step == AuthStep::Qr {
            match &self.auth.prompt {
                AuthPrompt::QrCode { link, qr_png } => Some((link.clone(), qr_png.clone())),
                _ => None,
            }
        } else {
            None
        };

        AuthVm {
            title,
            hint,
            error: self.auth.error.clone(),
            can_go_back: self.auth.can_go_back(),
            welcome: step == AuthStep::Welcome,
            show_input,
            secret: step == AuthStep::Password,
            placeholder,
            show_secondary: step == AuthStep::Registration,
            secondary_placeholder: t!("auth-last-name-optional"),
            submit: if step == AuthStep::Welcome {
                t!("auth-start")
            } else {
                t!("auth-continue")
            },
            qr_button: (step == AuthStep::Phone).then_some(t!("auth-use-qr")),
            phone_button: (step == AuthStep::Qr && details.leaves_qr)
                .then_some(t!("auth-use-phone")),
            resend_button: (step == AuthStep::Code
                && details.code.as_ref().is_some_and(|c| c.by_app))
            .then_some(t!("auth-resend-sms")),
            qr,
            country,
            connecting: step == AuthStep::Connecting,
            notice: t!("auth-unofficial-notice"),
        }
    }
}

#[cfg(test)]
mod tests;
