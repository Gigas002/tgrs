//! The sign-in screen.

use crate::{bridge::AuthPrompt, session::Session};
use tgrs_i18n::t;

/// The sign-in screen as drawn.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthVm {
    /// The heading.
    pub title: &'static str,
    /// What to do.
    pub hint: &'static str,
    /// The last error.
    pub error: Option<String>,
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
    /// The submit button.
    pub submit: &'static str,
    /// Offer QR-code sign-in, with this label.
    pub qr_button: Option<&'static str>,
    /// The QR code: the `tg://login` link and its PNG.
    pub qr: Option<(String, Vec<u8>)>,
    /// Still connecting: show a spinner, no form.
    pub connecting: bool,
    /// Unofficial client notice and account recovery address shown on the login screen.
    pub notice: &'static str,
}

impl Session {
    /// The sign-in screen as drawn.
    pub fn auth_vm(&self) -> AuthVm {
        let prompt = &self.auth.prompt;
        let (title, hint) = match prompt {
            AuthPrompt::Connecting => (t!("auth-connecting"), t!("auth-connecting-hint")),
            AuthPrompt::Login => (t!("auth-phone"), t!("auth-phone-hint")),
            AuthPrompt::QrCode { .. } => (t!("auth-qr"), t!("auth-qr-hint")),
            AuthPrompt::Code => (t!("auth-code"), t!("auth-code-hint")),
            AuthPrompt::EmailAddress => (t!("auth-email"), t!("auth-email-hint")),
            AuthPrompt::EmailCode => (t!("auth-email-code"), t!("auth-email-code-hint")),
            AuthPrompt::Password => (t!("auth-two-step"), t!("auth-two-step-hint")),
            AuthPrompt::Registration => (t!("auth-register"), t!("auth-register-hint")),
            AuthPrompt::Ready => (t!("auth-ready"), ""),
        };
        let show_input = !matches!(
            prompt,
            AuthPrompt::Connecting | AuthPrompt::QrCode { .. } | AuthPrompt::Ready
        );
        let placeholder = match prompt {
            AuthPrompt::Login => "+15551234567",
            AuthPrompt::Code | AuthPrompt::EmailCode => "12345",
            AuthPrompt::EmailAddress => "name@example.com",
            AuthPrompt::Password => t!("auth-password"),
            AuthPrompt::Registration => t!("auth-first-name"),
            _ => t!("auth-placeholder"),
        };
        AuthVm {
            title,
            hint,
            error: self.auth.error.clone(),
            show_input,
            secret: *prompt == AuthPrompt::Password,
            placeholder,
            show_secondary: *prompt == AuthPrompt::Registration,
            secondary_placeholder: t!("auth-last-name-optional"),
            submit: t!("auth-continue"),
            qr_button: (*prompt == AuthPrompt::Login).then_some(t!("auth-use-qr")),
            qr: match prompt {
                AuthPrompt::QrCode { link, qr_png } => Some((link.clone(), qr_png.clone())),
                _ => None,
            },
            connecting: *prompt == AuthPrompt::Connecting,
            notice: t!("auth-unofficial-notice"),
        }
    }
}

#[cfg(test)]
mod tests;
