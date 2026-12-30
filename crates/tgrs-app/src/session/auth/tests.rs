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

#[test]
fn qr_refresh_does_not_kick_user_off_phone_entry() {
    let mut s = state(
        AuthPrompt::QrCode {
            link: "tg://login?token=1".into(),
            qr_png: vec![1],
        },
        "",
        "",
    );
    s.show_phone();
    s.set_input("+1555".into());
    s.set_prompt(AuthPrompt::QrCode {
        link: "tg://login?token=2".into(),
        qr_png: vec![2],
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
            qr_png: vec![1, 2, 3],
        }
    );
    assert!(
        !qr_dbg.contains("SECRET_QR_TOKEN"),
        "leaked QR token: {qr_dbg}"
    );
}
