//! Signing in: the multi-step state machine, country selection, typed fields, and the last error.

use tgrs_client::LoginDetails;
use tgrs_core::countries::{self, Country};

use crate::bridge::{AuthAnswer, AuthPrompt};

/// Which step of the sign-in flow is currently shown.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthStep {
    /// Connecting to Telegram.
    Connecting,
    /// Landing page before choosing QR or phone sign-in.
    Welcome,
    /// Phone number entry with country selection.
    Phone,
    /// QR code scan screen.
    Qr,
    /// Login verification code entry.
    Code,
    /// Email address prompt.
    EmailAddress,
    /// Email verification code entry.
    EmailCode,
    /// Two-step cloud password entry.
    Password,
    /// New account registration (first and optional last name).
    Registration,
    /// Signed in.
    Ready,
}

/// The sign-in screen's state.
#[derive(Clone, PartialEq, Eq)]
pub struct AuthState {
    /// The step the backend last asked for.
    pub prompt: AuthPrompt,
    /// Explicit local navigation override (e.g. stepping back to Welcome or Phone).
    pub override_step: Option<AuthStep>,
    /// Whether the user has passed the initial Welcome screen.
    pub welcome_dismissed: bool,
    /// The main field: phone, code, email, password or first name.
    pub input: String,
    /// The second field: the last name when registering.
    pub secondary: String,
    /// The last phone number entered, kept when stepping back to Phone or showing the Code hint.
    pub last_phone: String,
    /// Selected or detected country ISO2 code (e.g. `"US"`).
    pub country_iso2: Option<&'static str>,
    /// Whether the searchable country picker is open on the Phone step.
    pub country_picker_open: bool,
    /// Search filter inside the country picker.
    pub country_query: String,
    /// The last error, shown under the form.
    pub error: Option<String>,
    /// What the backend knows for this step.
    pub details: LoginDetails,
    /// How often a step was asked for: the same one may be asked for again.
    pub asked: u32,
}

impl std::fmt::Debug for AuthState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthState")
            .field("prompt", &self.prompt)
            .field("override_step", &self.override_step)
            .field("welcome_dismissed", &self.welcome_dismissed)
            .field("input", &"<redacted>")
            .field("secondary", &"<redacted>")
            .field("last_phone", &"<redacted>")
            .field("country_iso2", &self.country_iso2)
            .field("country_picker_open", &self.country_picker_open)
            .field("error", &self.error)
            .field("asked", &self.asked)
            .finish()
    }
}

impl Default for AuthState {
    fn default() -> Self {
        Self {
            prompt: AuthPrompt::Connecting,
            override_step: None,
            welcome_dismissed: false,
            input: String::new(),
            secondary: String::new(),
            last_phone: String::new(),
            country_iso2: None,
            country_picker_open: false,
            country_query: String::new(),
            error: None,
            details: LoginDetails::default(),
            asked: 0,
        }
    }
}

/// Strips everything except ASCII digits from `text`.
pub(crate) fn digits_only(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

/// Normalizes a typed phone string for the backend (`+<digits>`).
pub(crate) fn normalized_phone(text: &str) -> Option<String> {
    let digits = digits_only(text);
    (!digits.is_empty()).then(|| format!("+{digits}"))
}

impl AuthState {
    /// Signed in.
    pub fn is_ready(&self) -> bool {
        self.prompt == AuthPrompt::Ready
    }

    /// Which step is currently visible to the user.
    pub fn step(&self) -> AuthStep {
        if self.prompt == AuthPrompt::Ready {
            return AuthStep::Ready;
        }
        if let Some(step) = self.override_step {
            return step;
        }
        match self.prompt {
            AuthPrompt::Connecting => AuthStep::Connecting,
            AuthPrompt::Login => {
                if self.welcome_dismissed {
                    AuthStep::Phone
                } else {
                    AuthStep::Welcome
                }
            }
            AuthPrompt::QrCode { .. } => AuthStep::Qr,
            AuthPrompt::Code => AuthStep::Code,
            AuthPrompt::EmailAddress => AuthStep::EmailAddress,
            AuthPrompt::EmailCode => AuthStep::EmailCode,
            AuthPrompt::Password => AuthStep::Password,
            AuthPrompt::Registration => AuthStep::Registration,
            AuthPrompt::Ready => AuthStep::Ready,
        }
    }

    /// Whether the current step can navigate back.
    pub fn can_go_back(&self) -> bool {
        matches!(
            self.step(),
            AuthStep::Phone
                | AuthStep::Qr
                | AuthStep::Code
                | AuthStep::EmailAddress
                | AuthStep::EmailCode
                | AuthStep::Password
                | AuthStep::Registration
        )
    }

    /// Moves to a new backend prompt, clearing fields and local overrides; clears `error` only
    /// when advancing to a different prompt so re-prompting the same step after a backend error
    /// keeps the message visible.
    pub fn set_prompt(&mut self, prompt: AuthPrompt) {
        let changed = self.prompt != prompt;
        let was_qr_refresh = matches!(
            (&self.prompt, &prompt),
            (AuthPrompt::QrCode { .. }, AuthPrompt::QrCode { .. })
        );
        self.asked = self.asked.wrapping_add(1);
        self.prompt = prompt;
        if was_qr_refresh && self.override_step == Some(AuthStep::Phone) {
            // The user is typing their phone number while QR refreshes in the background.
            return;
        }
        self.override_step = None;
        self.country_picker_open = false;
        self.country_query.clear();
        self.input.clear();
        self.secondary.clear();
        if changed {
            self.error = None;
        }
    }

    /// Updates the main input text and auto-detects the country on the Phone step.
    pub fn set_input(&mut self, text: String) {
        self.input = text;
        if self.step() == AuthStep::Phone {
            self.sync_country_from_input();
        }
    }

    /// Detects the matching country from the leading calling code in `self.input`.
    fn sync_country_from_input(&mut self) {
        let digits = digits_only(&self.input);
        let code = countries::calling_code(&digits);
        if code.is_empty() {
            return;
        }
        let current_matches = self
            .country_iso2
            .and_then(countries::by_iso2)
            .is_some_and(|c| c.code == code);
        if !current_matches {
            self.country_iso2 = countries::by_code(code).map(|c| c.iso2);
        }
    }

    /// Currently selected or detected country, if any.
    pub fn country(&self) -> Option<&'static Country> {
        self.country_iso2.and_then(countries::by_iso2)
    }

    /// Picks `iso2` from the country list, replacing any previous calling code in `input`.
    pub fn pick_country(&mut self, iso2: &'static str) {
        let Some(country) = countries::by_iso2(iso2) else {
            return;
        };
        let digits = digits_only(&self.input);
        let old_code = countries::calling_code(&digits);
        let national = digits.strip_prefix(old_code).unwrap_or(&digits);
        let combined = format!("{}{national}", country.code);
        self.input = if national.is_empty() {
            format!("+{} ", country.code)
        } else {
            countries::format_phone(&combined)
        };
        self.country_iso2 = Some(country.iso2);
        self.country_picker_open = false;
        self.country_query.clear();
    }

    /// Formatted phone preview for the Phone step (`+1 555 123 4567`), if any digits are typed.
    pub fn formatted_phone(&self) -> Option<String> {
        let digits = digits_only(&self.input);
        (!digits.is_empty()).then(|| countries::format_phone(&digits))
    }

    /// Navigates back one step in the sign-in flow.
    pub fn go_back(&mut self) {
        self.error = None;
        self.country_picker_open = false;
        self.country_query.clear();
        match self.step() {
            AuthStep::Code
            | AuthStep::EmailAddress
            | AuthStep::EmailCode
            | AuthStep::Password
            | AuthStep::Registration => {
                self.override_step = Some(AuthStep::Phone);
                self.input = self.last_phone.clone();
                self.sync_country_from_input();
            }
            AuthStep::Qr => {
                self.override_step = Some(if self.details.leaves_qr {
                    AuthStep::Phone
                } else {
                    AuthStep::Welcome
                });
                if self.override_step == Some(AuthStep::Phone) {
                    self.input = self.last_phone.clone();
                    self.sync_country_from_input();
                }
            }
            AuthStep::Phone => {
                self.welcome_dismissed = false;
                self.override_step = Some(AuthStep::Welcome);
            }
            AuthStep::Connecting | AuthStep::Welcome | AuthStep::Ready => {}
        }
    }

    /// Switches from QR code view to the Phone entry step.
    pub fn show_phone(&mut self) {
        self.welcome_dismissed = true;
        self.error = None;
        self.override_step = Some(AuthStep::Phone);
        self.input = self.last_phone.clone();
        self.sync_country_from_input();
    }

    /// The answer to the current step from the typed fields; `None` when the step
    /// takes no typed answer or the main field is blank.
    ///
    /// Passwords are kept verbatim (leading/trailing spaces may be intentional).
    pub fn answer(&self) -> Option<AuthAnswer> {
        match self.step() {
            AuthStep::Phone => normalized_phone(&self.input).map(AuthAnswer::Phone),
            AuthStep::Password => {
                (!self.input.is_empty()).then(|| AuthAnswer::Text(self.input.clone()))
            }
            step => {
                let primary = self.input.trim().to_owned();
                let secondary = self.secondary.trim().to_owned();
                if primary.is_empty() {
                    return None;
                }
                match step {
                    AuthStep::Registration => Some(AuthAnswer::Registration(primary, secondary)),
                    AuthStep::Code | AuthStep::EmailAddress | AuthStep::EmailCode => {
                        Some(AuthAnswer::Text(primary))
                    }
                    AuthStep::Connecting
                    | AuthStep::Welcome
                    | AuthStep::Phone
                    | AuthStep::Qr
                    | AuthStep::Password
                    | AuthStep::Ready => None,
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
