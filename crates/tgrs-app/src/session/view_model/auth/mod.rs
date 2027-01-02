//! The sign-in screen.

use tgrs_client::CodeSent;
use tgrs_i18n::t;

use crate::{
    bridge::AuthPrompt,
    qr::Qr,
    session::{
        Session,
        auth::{AuthStep, Shaken, call::Call},
    },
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

/// A code that is typed into cells.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CellsVm {
    /// The digits that are there, from the first cell on.
    pub digits: String,
    /// How many cells there are.
    pub count: usize,
    /// The code before was wrong, and no other is typed yet.
    pub wrong: bool,
    /// They tell that something is wrong.
    pub shaken: Shaken,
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
    /// What is bold in that.
    pub strong: Option<&'static str>,
    /// The last error.
    pub error: Option<String>,
    /// Whether a Back button is shown to return to the previous step.
    pub can_go_back: bool,
    /// Whether this is the Welcome landing step (primary CTA starts sign-in).
    pub welcome: bool,
    /// Show the text field (and the submit button).
    pub show_input: bool,
    /// Cells for the code instead of the field.
    pub cells: Option<CellsVm>,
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
    /// What helps with the field, under it: the password's hint.
    pub note: Option<String>,
    /// How far a call with a code is, under the cells or the field for it.
    pub call: Option<String>,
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
    /// It isn't there yet.
    pub qr_waits: bool,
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
            AuthStep::Code | AuthStep::EmailCode if page => self.code_page(),
            AuthStep::EmailAddress if page => (
                t!("auth-page-email").to_owned(),
                t!("auth-page-email-hint").to_owned(),
            ),
            AuthStep::Password if page => (
                t!("auth-page-password").to_owned(),
                t!("auth-page-password-hint").to_owned(),
            ),
            AuthStep::Registration if page => (
                t!("auth-page-name").to_owned(),
                t!("auth-page-name-hint").to_owned(),
            ),
            AuthStep::Code => {
                let phone = Some(self.auth.last_phone.clone()).filter(|phone| !phone.is_empty());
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
            AuthStep::Password if page => t!("auth-page-password-field"),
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
            let found = self.auth.found_countries().into_iter();
            let matches = found.map(|c| CountryRowVm {
                iso2: c.iso2,
                name: c.name,
                code: c.code,
                selected: Some(c) == selected,
            });
            CountryPickerVm {
                selected_label,
                calling_code: split.then_some(t!("auth-calling-code")),
                formatted_phone: self.auth.formatted_phone().filter(|_| !split),
                open: self.auth.country_picker_open,
                search_placeholder: t!("auth-country-search"),
                matches: matches.collect(),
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

        let by_app = step == AuthStep::Code && details.code.as_ref().is_some_and(|c| c.by_app);
        let password_hint = details.password_hint.as_deref();
        let note =
            password_hint.filter(|hint| page && step == AuthStep::Password && !hint.is_empty());

        let cells = self.auth.cells().map(|count| CellsVm {
            digits: self.auth.input.clone(),
            count,
            wrong: self.auth.error.is_some() && self.auth.input.is_empty(),
            shaken: self.auth.shaken,
        });

        AuthVm {
            step,
            title,
            hint,
            strong: (page && by_app).then_some(t!("auth-page-code-app")),
            error: self.auth.error.clone(),
            can_go_back: self.auth.can_go_back(),
            welcome: step == AuthStep::Welcome,
            show_input,
            cells,
            secret: step == AuthStep::Password,
            placeholder,
            example: !matches!(step, AuthStep::Password | AuthStep::Registration),
            show_secondary: step == AuthStep::Registration,
            secondary_placeholder: if page {
                t!("auth-page-last-name")
            } else {
                t!("auth-last-name-optional")
            },
            note: note.map(|hint| t!("auth-page-password-note", hint = hint)),
            call: self.auth.shown_call().map(Call::says),
            submit: match step {
                AuthStep::Welcome => t!("auth-start"),
                AuthStep::Password if page => t!("auth-page-submit"),
                AuthStep::Registration if page => t!("auth-page-sign-up"),
                _ if page => t!("auth-page-next"),
                _ => t!("auth-continue"),
            },
            qr_button: (step == AuthStep::Phone).then_some(by_qr),
            phone_button: (step == AuthStep::Qr && details.leaves_qr).then_some(by_phone),
            resend_button: by_app.then_some(t!("auth-resend-sms")),
            steps,
            qr: self.qr().filter(|_| step == AuthStep::Qr).cloned(),
            qr_waits: step == AuthStep::Qr
                && !matches!(self.auth.prompt, AuthPrompt::QrCode { .. }),
            country,
            connecting: step == AuthStep::Connecting,
            notice: t!("auth-unofficial-notice"),
        }
    }

    /// The title and the text of the page for a code: which number it is for, and where it is.
    fn code_page(&self) -> (String, String) {
        let phone = &self.auth.last_phone;
        let title = if phone.is_empty() {
            t!("auth-code").to_owned()
        } else {
            phone.clone()
        };
        let hint = match &self.auth.details.code {
            Some(CodeSent {
                email: Some(email), ..
            }) => t!("auth-page-email-code-hint", email = email.as_str()),
            None if self.auth.step() == AuthStep::EmailCode => {
                t!("auth-email-code-hint").to_owned()
            }
            Some(CodeSent { by_app: true, .. }) => {
                t!("auth-page-code-by-app", how = t!("auth-page-code-app"))
            }
            _ => t!("auth-page-code-hint").to_owned(),
        };
        (title, hint)
    }
}

#[cfg(test)]
mod tests;
