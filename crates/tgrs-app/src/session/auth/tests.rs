use super::*;

fn state(prompt: AuthPrompt, input: &str, secondary: &str) -> AuthState {
    AuthState {
        prompt,
        input: input.to_owned(),
        secondary: secondary.to_owned(),
        error: None,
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
    assert_eq!(s, state(AuthPrompt::Code, "", ""));
    assert!(!s.is_ready());
}
