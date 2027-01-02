//! Signing in: the multi-step state machine, country selection, typed fields, and the last error.

use std::time::Instant;

use tgrs_client::LoginDetails;
use tgrs_core::countries::{self, Country};

use crate::{
    bridge::{AuthAnswer, AuthPrompt},
    theme::sign_in::{Code, Layout, Phone, SignIn},
};

pub mod call;
pub mod cells;
pub mod turn;

use call::Call;

/// Whose calling code is there before anybody has chosen a country, as in Telegram Desktop.
const FIRST_COUNTRY: &str = "US";

/// The most digits a code can have in cells.
const MAX_CELLS: usize = 32;

/// The cells of a code tell that something is wrong with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Shaken {
    /// How often they have done so.
    pub times: u32,
    /// Which one it was the last time; `None` for all of them.
    pub cell: Option<usize>,
}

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
#[derive(Clone, PartialEq)]
pub struct AuthState {
    /// The step the backend last asked for.
    pub prompt: AuthPrompt,
    /// Explicit local navigation override (e.g. stepping back to Welcome or Phone).
    pub override_step: Option<AuthStep>,
    /// Whether the user has passed the initial Welcome screen.
    pub welcome_dismissed: bool,
    /// Somebody has to sign in, though Telegram isn't reached yet.
    pub needed: bool,
    /// Answered before Telegram asked.
    given: Option<AuthAnswer>,
    /// What was typed for the question that was asked last, and is looked at.
    answered: Option<AuthAnswer>,
    /// How the theme wants it.
    pub style: SignIn,
    /// A plus and the calling code, where that has a field of its own; `input` has the rest of
    /// the number then.
    pub calling_code: String,
    /// The main field: phone, code, email, password or first name.
    pub input: String,
    /// The second field: the last name when registering.
    pub secondary: String,
    /// The last phone number entered, kept when stepping back to Phone or showing the Code hint.
    pub last_phone: String,
    /// Selected or detected country ISO2 code (e.g. `"US"`).
    pub country_iso2: Option<&'static str>,
    /// Nobody chose that country, nor typed its code: it is the one there is at first.
    country_unasked: bool,
    /// Whether the searchable country picker is open on the Phone step.
    pub country_picker_open: bool,
    /// Search filter inside the country picker.
    pub country_query: String,
    /// The last error, shown under the form.
    pub error: Option<String>,
    /// What the backend knows for this step.
    pub details: LoginDetails,
    /// The call with a code, where the theme tells of it.
    pub call: Option<Call>,
    /// How often a step was asked for: the same one may be asked for again.
    pub asked: u32,
    /// What was wrong with a code in cells.
    pub shaken: Shaken,
}

impl std::fmt::Debug for AuthState {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthState")
            .field("prompt", &self.prompt)
            .field("override_step", &self.override_step)
            .field("welcome_dismissed", &self.welcome_dismissed)
            .field("needed", &self.needed)
            .field("given", &self.given)
            .field("answered", &self.answered)
            .field("calling_code", &"<redacted>")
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
            needed: false,
            given: None,
            answered: None,
            style: SignIn::default(),
            calling_code: String::new(),
            input: String::new(),
            secondary: String::new(),
            last_phone: String::new(),
            country_iso2: None,
            country_unasked: false,
            country_picker_open: false,
            country_query: String::new(),
            error: None,
            details: LoginDetails::default(),
            call: None,
            asked: 0,
            shaken: Shaken::default(),
        }
    }
}

/// Strips everything except ASCII digits from `text`.
pub(crate) fn digits_only(text: &str) -> String {
    text.chars().filter(char::is_ascii_digit).collect()
}

impl AuthState {
    /// Nobody is signed in yet, and the theme wants it like `style`.
    pub fn new(style: SignIn) -> Self {
        let mut auth = Self {
            style,
            ..Self::default()
        };
        auth.set_number("");
        auth
    }

    /// The theme wants it like `style` from now on; a number that is typed stays.
    pub fn restyle(&mut self, style: SignIn) {
        let number = match self.step() {
            AuthStep::Phone => self.formatted_phone().unwrap_or_default(),
            _ => String::new(),
        };
        let phone = std::mem::replace(&mut self.style, style).phone;
        if phone != style.phone {
            let typed = self.input.clone();
            self.set_number(&number);
            if self.step() != AuthStep::Phone {
                self.input = typed;
            }
        }
    }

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
            AuthPrompt::Connecting if self.is_early() => AuthStep::Welcome,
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
    ///
    /// Tells whether it changed anything: neither a QR code nor its renewal changes the page
    /// that somebody went to from it, nor does the connection those that were there without it.
    pub fn set_prompt(&mut self, prompt: AuthPrompt) -> bool {
        let changed = self.prompt != prompt;
        let stays = match &prompt {
            AuthPrompt::QrCode { .. } => {
                matches!(
                    self.override_step,
                    Some(AuthStep::Phone | AuthStep::Welcome)
                )
            }
            AuthPrompt::Login => {
                self.prompt == AuthPrompt::Connecting && self.override_step.is_some()
            }
            _ => false,
        };
        let number_refused =
            !changed && prompt == AuthPrompt::Login && self.step() == AuthStep::Phone;
        self.asked = self.asked.wrapping_add(1);
        self.answered = None;
        self.prompt = prompt;
        if stays {
            return false;
        }
        self.override_step = None;
        self.country_picker_open = false;
        self.country_query.clear();
        if !number_refused {
            self.set_number("");
        }
        self.secondary.clear();
        if changed {
            self.error = None;
        }
        true
    }

    /// Updates the main input text and auto-detects the country on the Phone step.
    pub fn set_input(&mut self, text: String) {
        if let Some(cells) = self.cells() {
            self.input = digits_only(&text).chars().take(cells).collect();
        } else if self.step() != AuthStep::Phone {
            self.input = text;
        } else if self.is_split() && !text.contains('+') {
            self.input = text;
            self.space_input();
        } else {
            self.set_number(&text);
        }
    }

    /// How many cells there are for the code that is asked for, if it has any.
    pub fn cells(&self) -> Option<usize> {
        let is_code = matches!(self.step(), AuthStep::Code | AuthStep::EmailCode);
        let length = self.details.code.as_ref().map_or(0, |code| code.length);
        let is_wanted = self.style.code == Code::Cells && is_code && length > 0;
        is_wanted.then_some(length.min(MAX_CELLS))
    }

    /// Whether there are cells, and a digit in each.
    pub fn fills_cells(&self) -> bool {
        self.cells() == Some(self.input.len())
    }

    /// `cell`, or all of them, shall tell that something is wrong.
    pub fn shake(&mut self, cell: Option<usize>) {
        let times = self.shaken.times.wrapping_add(1);
        self.shaken = Shaken { times, cell };
    }

    /// The calling code is typed: `text`. What can't be a part of it goes into the number;
    /// tells whether there was any.
    pub fn set_calling_code(&mut self, text: &str) -> bool {
        let digits = digits_only(text);
        let known = countries::calling_code(&digits).len();
        let is_begun = countries::all()
            .iter()
            .any(|country| country.code.starts_with(&digits));
        // No code is longer than four digits
        let (code, rest) = match (is_begun, known) {
            (true, _) => (digits.as_str(), ""),
            (false, 0) => (&digits[..digits.len().min(4)], ""),
            (false, known) => digits.split_at(known),
        };
        self.calling_code = format!("+{code}");
        self.input.insert_str(0, rest);
        self.space_input();
        self.follow_code(code);
        !rest.is_empty()
    }

    /// Whether the calling code has a field of its own.
    pub fn is_split(&self) -> bool {
        self.style.phone == Phone::Split
    }

    /// Puts `number`, with its calling code, into the field or the fields for it. Without one,
    /// the country chosen gives the calling code to a field of its own.
    fn set_number(&mut self, number: &str) {
        let digits = digits_only(number);
        let typed = countries::calling_code(&digits);
        if !self.is_split() {
            self.calling_code.clear();
            self.input = number.to_owned();
            if self.country_unasked {
                self.country_iso2 = None;
            }
        } else {
            let national = &digits[typed.len()..];
            let mut code = typed;
            if code.is_empty() {
                if self.country_iso2.is_none() {
                    self.country_iso2 = Some(FIRST_COUNTRY);
                    self.country_unasked = true;
                }
                code = self.country().map_or("", |country| country.code);
            }
            self.calling_code = format!("+{code}");
            self.input = national.to_owned();
            self.space_input();
        }
        if !typed.is_empty() {
            self.follow_code(typed);
        }
    }

    /// The digits of the number, its calling code first.
    fn number(&self) -> String {
        digits_only(&self.calling_code) + &digits_only(&self.input)
    }

    /// Puts the spaces into a number after its calling code as its country writes them.
    fn space_input(&mut self) {
        let code = digits_only(&self.calling_code);
        let whole = countries::format_phone(&self.number());
        // A code that is still typed can have a space in it
        let mut digits = whole.char_indices().filter(|(_, c)| c.is_ascii_digit());
        let rest = digits.nth(code.len()).map(|(at, _)| &whole[at..]);
        self.input = rest.unwrap_or_default().to_owned();
    }

    /// The country is one with this calling code, unless it was before.
    fn follow_code(&mut self, code: &str) {
        if self.country().is_none_or(|country| country.code != code) {
            self.country_iso2 = countries::by_code(code).map(|country| country.iso2);
        }
        self.country_unasked = false;
    }

    /// Somebody is in the country `iso2`, as far as Telegram knows; what they chose or typed
    /// themselves is better known.
    pub fn guess_country(&mut self, iso2: &str) {
        let known = self.country_iso2.is_some() && !self.country_unasked;
        let Some(country) = countries::by_iso2(iso2).filter(|_| !known) else {
            return;
        };
        self.country_iso2 = Some(country.iso2);
        self.country_unasked = false;
        if self.is_split() && digits_only(&self.input).is_empty() {
            self.calling_code = format!("+{}", country.code);
        }
    }

    /// Currently selected or detected country, if any.
    pub fn country(&self) -> Option<&'static Country> {
        self.country_iso2.and_then(countries::by_iso2)
    }

    /// The countries the search finds while they are open to choose from, the one chosen first.
    pub fn found_countries(&self) -> Vec<&'static Country> {
        if !self.country_picker_open {
            return Vec::new();
        }
        countries::search(&self.country_query, self.country())
    }

    /// Picks `iso2` from the country list, replacing any previous calling code in `input`.
    pub fn pick_country(&mut self, iso2: &'static str) {
        let Some(country) = countries::by_iso2(iso2) else {
            return;
        };
        if self.is_split() {
            self.calling_code = format!("+{}", country.code);
            self.space_input();
        } else {
            let digits = digits_only(&self.input);
            let old_code = countries::calling_code(&digits);
            let national = digits.strip_prefix(old_code).unwrap_or(&digits);
            let combined = format!("{}{national}", country.code);
            self.input = if national.is_empty() {
                format!("+{} ", country.code)
            } else {
                countries::format_phone(&combined)
            };
        }
        self.country_iso2 = Some(country.iso2);
        self.country_unasked = false;
        self.country_picker_open = false;
        self.country_query.clear();
    }

    /// Formatted phone preview for the Phone step (`+1 555 123 4567`), if any digits are typed.
    pub fn formatted_phone(&self) -> Option<String> {
        let typed = !digits_only(&self.input).is_empty();
        typed.then(|| countries::format_phone(&self.number()))
    }

    /// Whether the QR code is what is before the open page: over the window it is the first way
    /// to sign in, as in Telegram Desktop.
    pub fn is_after_qr(&self) -> bool {
        self.step() == AuthStep::Phone
            && self.style.layout == Layout::Page
            && self.details.leaves_qr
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
                self.set_number(&self.last_phone.clone());
            }
            AuthStep::Qr if self.details.leaves_qr && self.style.layout == Layout::Card => {
                self.override_step = Some(AuthStep::Phone);
                self.set_number(&self.last_phone.clone());
            }
            AuthStep::Qr | AuthStep::Phone => {
                self.welcome_dismissed = false;
                self.override_step = Some(AuthStep::Welcome);
            }
            AuthStep::Connecting | AuthStep::Welcome | AuthStep::Ready => {}
        }
    }

    /// Whether the pages to choose how to sign in are there though Telegram isn't reached yet.
    pub fn is_early(&self) -> bool {
        self.prompt == AuthPrompt::Connecting && self.needed && self.style.start_at_once
    }

    /// From the start page to the phone number.
    pub fn start(&mut self) {
        self.welcome_dismissed = true;
        self.error = None;
        self.override_step = self.is_early().then_some(AuthStep::Phone);
    }

    /// A QR code to sign in with is wanted: gives what to send for it now, if anything.
    pub fn want_qr(&mut self) -> Option<AuthAnswer> {
        self.welcome_dismissed = true;
        self.country_picker_open = false;
        self.error = None;
        self.override_step = self.style.start_at_once.then_some(AuthStep::Qr);
        self.give(AuthAnswer::QrCode)
    }

    /// `answer` if Telegram has asked; if not, it is given as soon as it does. While it looks
    /// at one, another would answer its next question.
    pub fn give(&mut self, answer: AuthAnswer) -> Option<AuthAnswer> {
        if self.is_early() {
            self.given = Some(answer);
            return None;
        }
        let is_too_much = match &answer {
            AuthAnswer::Text(_) | AuthAnswer::Registration(..) => self.answered.is_some(),
            AuthAnswer::Phone(_) => self.answered.as_ref() == Some(&answer),
            AuthAnswer::QrCode | AuthAnswer::ResendCode => return Some(answer),
        };
        if is_too_much {
            return None;
        }
        self.answered = Some(answer.clone());
        Some(answer)
    }

    /// The answer was wrong, or something else went wrong: this `message` tells.
    pub fn refuse(&mut self, message: String) {
        self.error = Some(message);
        self.answered = None;
        self.call.take_if(|call| *call == Call::Asked);
        if self.cells().is_some() {
            self.shake(None);
        }
    }

    /// The backend knows `details` now.
    pub fn learn(&mut self, details: LoginDetails, now: Instant) {
        if details.code != self.details.code {
            let page = self.style.layout == Layout::Page;
            let code = details.code.as_ref().filter(|code| page && !code.by_app);
            let after = code.and_then(|code| code.call_after);
            self.call = if self.call == Some(Call::Asked) {
                Some(Call::Made)
            } else {
                after.map(|after| Call::after(after, now))
            };
        }
        self.details = details;
    }

    /// The call, while the page for the code is there.
    pub fn shown_call(&self) -> Option<Call> {
        self.call.filter(|_| self.step() == AuthStep::Code)
    }

    /// Counts down to that call; `true` if it is time to ask Telegram for it.
    pub fn count_down(&mut self, now: Instant) -> bool {
        let shown = self.shown_call().is_some();
        let call = self.call.as_mut().filter(|_| shown);
        call.is_some_and(|call| call.pass(now))
    }

    /// What was given before Telegram asked, if it is still what the open page is for: they may
    /// have gone to another one, or be typing another number.
    pub fn take_given(&mut self) -> Option<AuthAnswer> {
        let given = self.given.take()?;
        let is_wanted = match &given {
            AuthAnswer::QrCode => self.step() == AuthStep::Qr,
            given => self.answer().as_ref() == Some(given),
        };
        is_wanted.then_some(given)
    }

    /// Switches from QR code view to the Phone entry step.
    pub fn show_phone(&mut self) {
        self.welcome_dismissed = true;
        self.error = None;
        self.override_step = Some(AuthStep::Phone);
        self.set_number(&self.last_phone.clone());
    }

    /// The answer to the current step from the typed fields; `None` when the step
    /// takes no typed answer or the main field is blank.
    ///
    /// Passwords are kept verbatim (leading/trailing spaces may be intentional).
    pub fn answer(&self) -> Option<AuthAnswer> {
        match self.step() {
            AuthStep::Phone => {
                let typed = !digits_only(&self.input).is_empty();
                typed.then(|| AuthAnswer::Phone(format!("+{}", self.number())))
            }
            AuthStep::Password => {
                (!self.input.is_empty()).then(|| AuthAnswer::Text(self.input.clone()))
            }
            _ if self.cells().is_some_and(|cells| self.input.len() < cells) => None,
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

/// Where the caret goes when `after` takes the place of `before`, in which it was at `caret`:
/// behind the same letters if only the spaces between them are others, as in a phone number,
/// and at the end otherwise.
pub fn caret_after(before: &str, caret: usize, after: &str) -> usize {
    fn letters(text: &str) -> impl Iterator<Item = char> {
        text.chars().filter(|c| *c != ' ')
    }
    if !letters(before).eq(letters(after)) {
        return after.len();
    }
    let behind = before.get(..caret).map_or(0, |text| letters(text).count());
    let mut ends = after.char_indices().filter(|(_, c)| *c != ' ');
    match behind.checked_sub(1).and_then(|last| ends.nth(last)) {
        Some((at, letter)) => at + letter.len_utf8(),
        None => 0,
    }
}

#[cfg(test)]
mod tests;
