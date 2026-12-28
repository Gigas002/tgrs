use super::*;

fn state(prompt: AuthPrompt, input: &str, secondary: &str) -> AuthState {
    AuthState {
        prompt,
        input: input.to_owned(),
        secondary: secondary.to_owned(),
        error: None,
        ..AuthState::default()
    }
}

#[test]
fn answers_follow_the_step() {
    assert!(matches!(
        state(AuthPrompt::Login, " +100 ", "").answer(),
        Some(AuthAnswer::Phone(p)) if p == "+100"
    ));
    assert!(matches!(
        state(AuthPrompt::Registration, "Ann", " Lee ").answer(),
        Some(AuthAnswer::Registration(f, l)) if f == "Ann" && l == "Lee"
    ));
    assert!(matches!(
        state(AuthPrompt::Password, "pw", "").answer(),
        Some(AuthAnswer::Text(t)) if t == "pw"
    ));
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
