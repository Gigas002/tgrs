//! The text boxes of forms: what is in them, and where what is typed goes.

use tgrs_app::session::{Action, Input, Session, auth::caret_after};
use tgrs_xilem_ui::atoms::text_box::{Field, Look, field};
use xilem::masonry::core::ArcStr;

use super::Any;
use crate::state::AppState;

/// What is in `input`.
fn text_of(session: &Session, input: Input) -> &str {
    match input {
        Input::Auth => &session.auth.input,
        Input::AuthSecondary => &session.auth.secondary,
        Input::AuthCallingCode => &session.auth.calling_code,
        Input::AuthCountrySearch => &session.auth.country_query,
        Input::ChatFilter => &session.sidebar.filter,
        Input::Composer => &session.composer.text,
        Input::Overlay => session.overlay.input().unwrap_or_default(),
    }
}

/// What typing in `input` does, and the Enter key.
fn actions_of(input: Input) -> (fn(String) -> Action, Option<Action>) {
    match input {
        Input::Auth => (Action::SetAuthInput, Some(Action::SubmitAuth)),
        Input::AuthSecondary => (Action::SetAuthSecondary, Some(Action::SubmitAuth)),
        Input::AuthCallingCode => (Action::SetAuthCallingCode, Some(Action::SubmitAuth)),
        Input::AuthCountrySearch => (
            Action::SetAuthCountryQuery,
            Some(Action::PickFoundAuthCountry),
        ),
        Input::ChatFilter => (Action::SetChatFilter, None),
        Input::Composer => (Action::SetComposerText, Some(Action::SendComposer)),
        Input::Overlay => (Action::SetOverlayInput, Some(Action::SubmitOverlay)),
    }
}

/// Where the caret is after what was typed made `before` to `after`: Masonry doesn't tell.
fn caret_in(before: &str, after: &str) -> usize {
    let same = |(a, b): &(char, char)| a == b;
    let start = before.chars().zip(after.chars()).take_while(same);
    let start: usize = start.map(|(c, _)| c.len_utf8()).sum();
    let (before, after) = (&before[start..], &after[start..]);
    let end = before.chars().rev().zip(after.chars().rev());
    let end: usize = end.take_while(same).map(|(c, _)| c.len_utf8()).sum();
    start + after.len() - end
}

/// The text box `input`, for `purpose`.
pub(super) fn text_field(
    state: &AppState,
    input: Input,
    purpose: impl Into<ArcStr>,
    look: Look,
) -> Any {
    let (typed, enter) = actions_of(input);
    let has = Field {
        text: text_of(&state.session, input).to_owned(),
        purpose: purpose.into(),
        look,
        focus: state.focus_request(input),
        active: state.focused == Some(input),
        caret: state.caret,
    };
    field(
        has,
        state.theme,
        move |state: &mut AppState, text| {
            let caret = caret_in(text_of(&state.session, input), &text);
            state.dispatch(typed(text.clone()));
            state.caret = Some(caret_after(&text, caret, text_of(&state.session, input)));
        },
        move |state: &mut AppState| {
            if let Some(action) = enter.clone() {
                state.dispatch(action);
            }
        },
        move |state: &mut AppState, gained| state.focus_moved(input, gained),
    )
}

#[cfg(test)]
mod tests;
