use tgrs_client::CodeSent;

use super::*;

fn state(prompt: AuthPrompt, input: &str, secondary: &str) -> AuthState {
    AuthState {
        prompt,
        welcome_dismissed: true,
        input: input.to_owned(),
        secondary: secondary.to_owned(),
        error: None,
        ..AuthState::default()
    }
}

#[test]
fn answers_follow_the_step() {
    assert_eq!(
        state(AuthPrompt::Login, " +1 (555) 123-4567 ", "").answer(),
        Some(AuthAnswer::Phone("+15551234567".into()))
    );
    assert_eq!(
        state(AuthPrompt::Registration, "Ann", " Lee ").answer(),
        Some(AuthAnswer::Registration("Ann".into(), "Lee".into()))
    );
    assert_eq!(
        state(AuthPrompt::Password, "pw", "").answer(),
        Some(AuthAnswer::Text("pw".into()))
    );
}

#[test]
fn blank_fields_and_steps_without_input_give_no_answer() {
    assert!(state(AuthPrompt::Code, "  ", "").answer().is_none());
    assert!(state(AuthPrompt::Connecting, "x", "").answer().is_none());
    assert!(state(AuthPrompt::Ready, "x", "").answer().is_none());
}

#[test]
fn a_new_step_clears_fields_and_error() {
    let mut s = state(AuthPrompt::Login, "a", "b");
    s.error = Some("bad".into());
    s.set_prompt(AuthPrompt::Code);
    let mut fresh = state(AuthPrompt::Code, "", "");
    fresh.asked = 1;
    assert_eq!(s, fresh);
    assert!(!s.is_ready());
}

#[test]
fn reprompting_the_same_step_keeps_the_error_visible() {
    let mut s = state(AuthPrompt::Code, "22222", "");
    s.error = Some("PHONE_CODE_INVALID".into());
    s.set_prompt(AuthPrompt::Code);
    assert_eq!(s.asked, 1, "a step that is asked for again can be told");
    assert_eq!(s.input, "");
    assert_eq!(s.error.as_deref(), Some("PHONE_CODE_INVALID"));
}

#[test]
fn country_detection_and_picking_format_phone_numbers() {
    let mut s = state(AuthPrompt::Login, "", "");
    s.set_input("+994501234567".into());
    assert_eq!(s.country().map(|c| c.iso2), Some("AZ"));
    assert_eq!(s.formatted_phone().as_deref(), Some("+994 50 123 4567"));

    s.pick_country("US");
    assert_eq!(s.country().map(|c| c.iso2), Some("US"));
    assert_eq!(s.input, "+1 501 234 567");
}

#[test]
fn back_navigation_returns_to_phone_with_saved_number() {
    let mut s = state(AuthPrompt::Code, "", "");
    s.last_phone = "+1 555 123 4567".into();
    s.go_back();
    assert_eq!(s.step(), AuthStep::Phone);
    assert_eq!(s.input, "+1 555 123 4567");
    assert_eq!(s.answer(), Some(AuthAnswer::Phone("+15551234567".into())));

    s.go_back();
    assert_eq!(s.step(), AuthStep::Welcome);
}

/// Somebody types their number, with a field for the calling code.
fn split() -> AuthState {
    let mut s = AuthState::new(SignIn {
        phone: Phone::Split,
        ..SignIn::default()
    });
    s.set_prompt(AuthPrompt::Login);
    s.welcome_dismissed = true;
    s
}

fn country(s: &AuthState) -> Option<&'static str> {
    s.country().map(|country| country.iso2)
}

#[test]
fn a_calling_code_in_its_own_field_belongs_to_the_number() {
    let mut s = split();
    assert_eq!((s.calling_code.as_str(), country(&s)), ("+1", Some("US")));
    assert_eq!(s.answer(), None);
    s.set_input("5551234567".into());
    assert_eq!(s.input, "555 123 4567");
    assert_eq!(s.formatted_phone().unwrap(), "+1 555 123 4567");
    assert_eq!(s.answer(), Some(AuthAnswer::Phone("+15551234567".into())));
    // Another country has the same number, with its own spaces
    s.pick_country("AZ");
    assert_eq!(
        (s.calling_code.as_str(), s.input.as_str()),
        ("+994", "55 512 34567")
    );
    // A whole number, such as one that was copied
    s.set_input("+49 151 23456789".into());
    assert_eq!((s.calling_code.as_str(), country(&s)), ("+49", Some("DE")));
    assert_eq!(digits_only(&s.input), "15123456789");
}

#[test]
fn what_is_typed_after_the_calling_code_goes_on_in_the_number() {
    let mut s = split();
    // Codes of four digits begin like this
    assert!(!s.set_calling_code("+12"));
    assert_eq!((s.calling_code.as_str(), country(&s)), ("+12", None));
    assert!(s.set_calling_code("+125"));
    assert_eq!((s.calling_code.as_str(), s.input.as_str()), ("+1", "25"));
    assert_eq!(country(&s), Some("US"));
    assert!(!s.set_calling_code(""));
    assert_eq!((s.calling_code.as_str(), country(&s)), ("+", None));
    // Nobody has such a code
    assert!(!s.set_calling_code("+00000"));
    assert_eq!(s.calling_code, "+0000");
}

#[test]
fn a_guessed_country_doesnt_replace_a_chosen_one() {
    let mut s = split();
    s.guess_country("DE");
    assert_eq!((s.calling_code.as_str(), country(&s)), ("+49", Some("DE")));
    s.pick_country("US");
    s.guess_country("DE");
    assert_eq!((s.calling_code.as_str(), country(&s)), ("+1", Some("US")));
}

#[test]
fn a_typed_number_stays_when_the_theme_changes() {
    let mut s = split();
    s.pick_country("AZ");
    s.set_input("501234567".into());
    let both = s.style;
    s.restyle(SignIn::default());
    assert_eq!(
        (s.calling_code.as_str(), s.input.as_str()),
        ("", "+994 50 123 4567")
    );
    s.restyle(both);
    assert_eq!(
        (s.calling_code.as_str(), s.input.as_str()),
        ("+994", "50 123 4567")
    );
    // The number is there again after a step back, and no other step has two fields
    s.last_phone = s.formatted_phone().unwrap();
    s.set_prompt(AuthPrompt::Code);
    s.set_input("12345".into());
    s.restyle(SignIn::default());
    assert_eq!(s.input, "12345");
    s.restyle(both);
    assert_eq!(s.answer(), Some(AuthAnswer::Text("12345".into())));
    s.go_back();
    assert_eq!(
        (s.calling_code.as_str(), s.input.as_str()),
        ("+994", "50 123 4567")
    );
}

#[test]
fn qr_refresh_does_not_kick_user_off_phone_entry() {
    let mut s = state(
        AuthPrompt::QrCode {
            link: "tg://login?token=1".into(),
        },
        "",
        "",
    );
    s.show_phone();
    s.set_input("+1555".into());
    s.set_prompt(AuthPrompt::QrCode {
        link: "tg://login?token=2".into(),
    });
    assert_eq!(s.step(), AuthStep::Phone);
    assert_eq!(s.input, "+1555");
}

#[test]
fn password_preserves_spaces_and_auth_debug_redacts_secrets() {
    let s = state(AuthPrompt::Password, "  my pass  ", "");
    assert_eq!(s.answer(), Some(AuthAnswer::Text("  my pass  ".into())));

    let state_dbg = format!("{s:?}");
    assert!(
        !state_dbg.contains("my pass"),
        "leaked password: {state_dbg}"
    );

    let ans_dbg = format!("{:?}", AuthAnswer::Text("top-secret-code".into()));
    assert!(
        !ans_dbg.contains("top-secret-code"),
        "leaked answer: {ans_dbg}"
    );

    let qr_dbg = format!(
        "{:?}",
        AuthPrompt::QrCode {
            link: "tg://login?token=SECRET_QR_TOKEN".into(),
        }
    );
    assert!(
        !qr_dbg.contains("SECRET_QR_TOKEN"),
        "leaked QR token: {qr_dbg}"
    );
}

#[test]
fn only_a_code_of_digits_has_cells() {
    let cells = |code, length, prompt| {
        let mut auth = AuthState::new(SignIn {
            code,
            ..SignIn::default()
        });
        auth.details.code = Some(CodeSent {
            length,
            ..CodeSent::default()
        });
        auth.set_prompt(prompt);
        auth.set_input("12 34-56".into());
        (auth.cells(), auth.input)
    };
    let typed = |text: &str| text.to_owned();
    let by_cells = |length, prompt| cells(Code::Cells, length, prompt);
    assert_eq!(by_cells(5, AuthPrompt::Code), (Some(5), typed("12345")));
    assert_eq!(by_cells(6, AuthPrompt::EmailCode).0, Some(6));
    assert_eq!(by_cells(0, AuthPrompt::Code), (None, typed("12 34-56")));
    assert_eq!(by_cells(5, AuthPrompt::Password).0, None);
    assert_eq!(cells(Code::Field, 5, AuthPrompt::Code).0, None);
}

#[test]
fn carets_stay_behind_the_same_letters() {
    assert_eq!(caret_after("5551", 4, "555 1"), 5);
    assert_eq!(caret_after("555 1234", 5, "555 123 4"), 5);
    assert_eq!(caret_after("555 1", 0, "5551"), 0);
    assert_eq!(caret_after("a", 1, "another"), 7);
}
