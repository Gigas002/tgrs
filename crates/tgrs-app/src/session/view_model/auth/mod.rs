//! The sign-in screen.

use crate::{bridge::AuthPrompt, session::Session};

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
}

impl Session {
    /// The sign-in screen as drawn.
    pub fn auth_vm(&self) -> AuthVm {
        let prompt = &self.auth.prompt;
        let (title, hint) = match prompt {
            AuthPrompt::Connecting => ("Connecting to Telegram…", "Initializing TDLib session"),
            AuthPrompt::Login => (
                "Sign in to Telegram",
                "Enter your phone number with country code (e.g. +15551234567), or sign in with a QR code.",
            ),
            AuthPrompt::QrCode { .. } => (
                "Scan QR Code",
                "Open Telegram on your phone → Settings → Devices → Link Desktop Device.",
            ),
            AuthPrompt::Code => (
                "Verification Code",
                "Enter the login code sent by Telegram.",
            ),
            AuthPrompt::EmailAddress => (
                "Email Address",
                "Telegram requires an email address to continue.",
            ),
            AuthPrompt::EmailCode => (
                "Email Code",
                "Enter the verification code sent to your email.",
            ),
            AuthPrompt::Password => (
                "Two-Step Verification",
                "Enter your Telegram cloud password.",
            ),
            AuthPrompt::Registration => (
                "Create Account",
                "Enter your first name (and optional last name).",
            ),
            AuthPrompt::Ready => ("Ready", ""),
        };
        let show_input = !matches!(
            prompt,
            AuthPrompt::Connecting | AuthPrompt::QrCode { .. } | AuthPrompt::Ready
        );
        let placeholder = match prompt {
            AuthPrompt::Login => "+15551234567",
            AuthPrompt::Code | AuthPrompt::EmailCode => "12345",
            AuthPrompt::EmailAddress => "name@example.com",
            AuthPrompt::Password => "Password",
            AuthPrompt::Registration => "First name",
            _ => "Type here…",
        };
        AuthVm {
            title,
            hint,
            error: self.auth.error.clone(),
            show_input,
            secret: *prompt == AuthPrompt::Password,
            placeholder,
            show_secondary: *prompt == AuthPrompt::Registration,
            secondary_placeholder: "Last name (optional)",
            submit: "Continue",
            qr_button: (*prompt == AuthPrompt::Login).then_some("Log in with QR Code"),
            qr: match prompt {
                AuthPrompt::QrCode { link, qr_png } => Some((link.clone(), qr_png.clone())),
                _ => None,
            },
            connecting: *prompt == AuthPrompt::Connecting,
        }
    }
}

#[cfg(test)]
mod tests;
