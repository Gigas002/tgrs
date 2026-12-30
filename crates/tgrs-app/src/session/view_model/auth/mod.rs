//! The sign-in screen.

use tgrs_core::countries;
use tgrs_i18n::t;

use crate::{
    qr::Qr,
    session::{Session, auth::AuthStep},
    theme::sign_in::Layout,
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
    /// Label on the selector button (e.g. `"USA (+1)"` or `"Choose country"`); only the name
    /// where the calling code has a field.
    pub selected_label: String,
    /// What the field for the calling code is called, if it has its own.
    pub calling_code: Option<&'static str>,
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
    /// What is asked for.
    pub step: AuthStep,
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
    /// It is an example of what to type, not what the field is for.
    pub example: bool,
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
    /// What to do with the QR code, one after the other, if the theme wants a list of it.
    pub steps: Vec<&'static str>,
    /// The QR code of the `tg://login` link.
    pub qr: Option<Qr>,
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
        let style = &self.config.sign_in;
        // The words tell what is around them
        let page = style.layout == Layout::Page;
        let (title, hint) = match step {
            AuthStep::Connecting => (
                t!("auth-connecting").to_owned(),
                t!("auth-connecting-hint").to_owned(),
            ),
            AuthStep::Welcome => (
                t!("auth-welcome-title").to_owned(),
                t!("auth-welcome-hint").to_owned(),
            ),
            AuthStep::Phone if page => (
                t!("auth-page-phone").to_owned(),
                t!("auth-page-phone-hint").to_owned(),
            ),
            AuthStep::Phone => (
                t!("auth-phone").to_owned(),
                t!("auth-phone-hint").to_owned(),
            ),
            AuthStep::Qr => {
                let title = if page {
                    t!("auth-page-qr")
                } else {
                    t!("auth-qr")
                };
                (title.to_owned(), t!("auth-qr-hint").to_owned())
            }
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
            AuthStep::Phone if self.auth.is_split() => t!("auth-phone-number"),
            AuthStep::Phone => "+1 555 123 4567",
            AuthStep::Code | AuthStep::EmailCode => "12345",
            AuthStep::EmailAddress => "name@example.com",
            AuthStep::Password => t!("auth-password"),
            AuthStep::Registration => t!("auth-first-name"),
            _ => t!("auth-placeholder"),
        };

        let country = (step == AuthStep::Phone).then(|| {
            let selected = self.auth.country();
            let split = self.auth.is_split();
            let selected_label = match selected {
                Some(c) if split => c.name.to_owned(),
                None if split && self.auth.calling_code.len() > 1 => {
                    t!("auth-country-unknown").to_owned()
                }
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
                calling_code: split.then_some(t!("auth-calling-code")),
                formatted_phone: self.auth.formatted_phone().filter(|_| !split),
                open: self.auth.country_picker_open,
                search_placeholder: t!("auth-country-search"),
                matches,
            }
        });

        let steps = if step == AuthStep::Qr && style.numbered_steps {
            vec![
                t!("auth-qr-step-open"),
                t!("auth-qr-step-link"),
                t!("auth-qr-step-scan"),
            ]
        } else {
            Vec::new()
        };
        let (by_qr, by_phone) = if page {
            (t!("auth-page-use-qr"), t!("auth-page-use-phone"))
        } else {
            (t!("auth-use-qr"), t!("auth-use-phone"))
        };

        AuthVm {
            step,
            title,
            hint,
            error: self.auth.error.clone(),
            can_go_back: self.auth.can_go_back(),
            welcome: step == AuthStep::Welcome,
            show_input,
            secret: step == AuthStep::Password,
            placeholder,
            example: !matches!(step, AuthStep::Password | AuthStep::Registration),
            show_secondary: step == AuthStep::Registration,
            secondary_placeholder: t!("auth-last-name-optional"),
            submit: match step {
                AuthStep::Welcome => t!("auth-start"),
                AuthStep::Phone if page => t!("auth-page-next"),
                _ => t!("auth-continue"),
            },
            qr_button: (step == AuthStep::Phone).then_some(by_qr),
            phone_button: (step == AuthStep::Qr && details.leaves_qr).then_some(by_phone),
            resend_button: (step == AuthStep::Code
                && details.code.as_ref().is_some_and(|c| c.by_app))
            .then_some(t!("auth-resend-sms")),
            steps,
            qr: self.qr().filter(|_| step == AuthStep::Qr).cloned(),
            country,
            connecting: step == AuthStep::Connecting,
            notice: t!("auth-unofficial-notice"),
        }
    }
}

#[cfg(test)]
mod tests;
