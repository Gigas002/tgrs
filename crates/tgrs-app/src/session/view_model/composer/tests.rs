use super::*;
use crate::session::{Action, MessageOp, test_support::Harness};

#[test]
fn banner_shows_reply_or_edit() {
    let mut h = Harness::new();
    assert!(h.session.composer_vm().banner.is_none());
    h.act(Action::Message(MessageOp::Reply, 4));
    let b = h.session.composer_vm().banner.unwrap();
    assert!(!b.editing && b.text.starts_with("Replying to #4: "));
    assert!(b.title.starts_with("Reply to ") && !b.snippet.is_empty());
    h.act(Action::Message(MessageOp::Edit, 3));
    let b = h.session.composer_vm().banner.unwrap();
    assert!(b.editing && b.text == "Editing message #3");
    assert!(b.title == "Edit message" && !b.snippet.is_empty());
}

#[test]
fn inline_panel_titles_the_query() {
    let mut h = Harness::new();
    h.act(Action::SetComposerText("@gif cats".into()));
    let p = h.session.composer_vm().inline.unwrap();
    assert_eq!(p.title, "@gif cats");
    assert_eq!(p.notice, Some("Loading…"));
    assert!(!p.grid && p.results.is_empty());
}

#[test]
fn picker_lists_tabs_and_topics() {
    let mut h = Harness::new();
    assert!(h.session.composer_vm().picker.is_none());
    h.act(Action::TogglePicker);
    let p = h.session.composer_vm().picker.unwrap();
    assert_eq!(p.tab, PickerTab::Stickers);
    assert!(p.tabs.iter().filter(|t| t.active).count() == 1);
    assert_eq!(p.gif_topics[2], ("cat", "@gif cat".to_owned()));
}
