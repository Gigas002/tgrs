use tgrs_core::model::{ChatKind, Profile};

use super::*;
use crate::{screens::profile_popup::view_model::props, ui::tests::create_test_app_context};

fn person() -> Profile {
    Profile {
        chat_id: 5,
        kind: ChatKind::Private,
        name: "Ada Lovelace".to_owned(),
        usernames: vec!["ada".to_owned()],
        bio: "Poet of science".to_owned(),
        id: 5,
        is_loaded: true,
        ..Profile::default()
    }
}

fn text(lines: &[Line<'_>]) -> Vec<String> {
    lines
        .iter()
        .map(|line| {
            line.spans
                .iter()
                .map(|span| span.content.as_ref())
                .collect()
        })
        .collect()
}

#[test]
fn wrap_breaks_at_spaces_line_breaks_and_long_words() {
    assert_eq!(wrap("one two three", 7), ["one two", "three"]);
    assert_eq!(wrap("first\nsecond", 20), ["first", "second"]);
    assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
    assert_eq!(wrap("", 5), [""]);
}

#[test]
fn labels_line_up_before_wrapped_values() {
    let app_context = create_test_app_context();
    let profile = Profile {
        bio: "a bio that goes on".to_owned(),
        ..person()
    };
    // Labels are 8 wide ("Username") with two spaces, leaving 10 for values
    let lines = lines(app_context.theme(), &props(&profile), 20);
    assert_eq!(
        text(&lines),
        [
            "Username  @ada",
            "     Bio  a bio that",
            "          goes on",
            "      ID  5",
        ]
    );
}

#[test]
fn a_profile_still_loading_says_so() {
    let app_context = create_test_app_context();
    let profile = Profile {
        is_loaded: false,
        ..person()
    };
    let lines = text(&lines(app_context.theme(), &props(&profile), 40));
    assert_eq!(lines.last().map(String::as_str), Some("Loading…"));
}
