use std::collections::BTreeSet;

use super::*;
use crate::session::{Input, test_support::Harness};

#[test]
fn a_key_press_finds_its_shortcut() {
    let find = |ctrl, alt, shift, key| shortcut(&chord(ctrl, alt, shift, key));
    assert!(matches!(
        find(true, false, true, "Up"),
        Some(Action::StepFolder(-1))
    ));
    assert!(matches!(
        find(true, false, false, "F"),
        Some(Action::Open(Open::SearchMessages))
    ));
    assert!(matches!(
        find(false, false, false, "Escape"),
        Some(Action::Dismiss)
    ));
    assert!(find(false, false, false, "f").is_none());
    assert!(find(true, true, false, "f").is_none());
}

#[test]
fn every_chord_is_there_once() {
    let all = shortcuts();
    let composer = COMPOSER_KEYS.iter().map(|(chord, _)| *chord);
    let chords: BTreeSet<&str> = all
        .iter()
        .map(|(chord, _)| *chord)
        .chain(composer)
        .collect();
    assert_eq!(chords.len(), all.len() + COMPOSER_KEYS.len());
}

#[test]
fn the_chat_filter_gets_the_focus() {
    let mut h = Harness::new();
    let fx = h.act(shortcut("ctrl-k").unwrap());
    assert_eq!(fx.focus, Some(Input::ChatFilter));
}

#[test]
fn marks_go_around_the_selection_and_away_again() {
    let (text, selection) = format_text("say hello now", 4..9, "**");
    assert_eq!(
        (text.as_str(), selection.clone()),
        ("say **hello** now", 6..11)
    );
    let (text, selection) = format_text(&text, selection, "**");
    assert_eq!((text.as_str(), selection), ("say hello now", 4..9));
    assert_eq!(format_text("a", 1..1, "`"), ("a``".to_owned(), 2..2));
    // A range inside a character takes all of it
    assert_eq!(format_text("日本", 1..2, "~~").0, "~~日~~本");
}

#[test]
fn the_whole_text_can_be_formatted() {
    assert_eq!(format_all("hello", "**"), "**hello**");
    assert_eq!(format_all("**hello**", "**"), "hello");
    assert_eq!(format_all("", "**"), "");
}
