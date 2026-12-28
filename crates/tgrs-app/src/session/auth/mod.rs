//! Signing in: the step TDLib asks for, what the user typed, and the last error.

use tgrs_client::LoginDetails;

use crate::bridge::{AuthAnswer, AuthPrompt};

/// The sign-in screen's state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthState {
    /// The step TDLib asks for.
    pub prompt: AuthPrompt,
    /// The main field: phone, code, email, password or first name.
    pub input: String,
    /// The second field: the last name when registering.
    pub secondary: String,
    /// The last error, shown under the form.
    pub error: Option<String>,
    /// What the backend knows for this step.
    pub details: LoginDetails,
    /// How often a step was asked for: the same one may be asked for again.
    pub asked: u32,
}

impl Default for AuthState {
    fn default() -> Self {
        Self {
            prompt: AuthPrompt::Connecting,
            input: String::new(),
            secondary: String::new(),
            error: None,
            details: LoginDetails::default(),
            asked: 0,
        }
    }
}

impl AuthState {
    /// Signed in.
    pub fn is_ready(&self) -> bool {
        self.prompt == AuthPrompt::Ready
    }

    /// Moves to a new step, clearing the fields; clears `error` only when advancing to a
    /// different step so re-prompting the same step after a backend error keeps the message
    /// visible.
    pub fn set_prompt(&mut self, prompt: AuthPrompt) {
        let changed = self.prompt != prompt;
        self.asked = self.asked.wrapping_add(1);
        self.prompt = prompt;
        self.input.clear();
        self.secondary.clear();
        if changed {
            self.error = None;
        }
    }

    /// The answer to the current step from the typed fields (trimmed); `None` when the step
    /// takes no typed answer or the main field is blank.
    pub fn answer(&self) -> Option<AuthAnswer> {
        let primary = self.input.trim().to_owned();
        let secondary = self.secondary.trim().to_owned();
        if primary.is_empty() {
            return None;
        }
        match self.prompt {
            AuthPrompt::Login => Some(AuthAnswer::Phone(primary)),
            AuthPrompt::Registration => Some(AuthAnswer::Registration(primary, secondary)),
            AuthPrompt::Code
            | AuthPrompt::EmailAddress
            | AuthPrompt::EmailCode
            | AuthPrompt::Password => Some(AuthAnswer::Text(primary)),
            AuthPrompt::Connecting | AuthPrompt::QrCode { .. } | AuthPrompt::Ready => None,
        }
    }
}

#[cfg(test)]
mod tests;
