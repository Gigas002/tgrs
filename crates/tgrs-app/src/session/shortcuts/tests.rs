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
    let chords: BTreeSet<&str> = all.iter().map(|(chord, _)| *chord).collect();
    assert_eq!(chords.len(), all.len());
}

#[test]
fn the_chat_filter_gets_the_focus() {
    let mut h = Harness::new();
    let fx = h.act(shortcut("ctrl-k").unwrap());
    assert_eq!(fx.focus, Some(Input::ChatFilter));
}
