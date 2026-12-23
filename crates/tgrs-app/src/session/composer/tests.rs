use super::*;

fn response(bot: &str, query: &str) -> InlineQueryResponse {
    InlineQueryResponse {
        query_id: 1,
        bot_username: bot.to_owned(),
        query: query.to_owned(),
        results: Vec::new(),
        next_offset: String::new(),
    }
}

#[test]
fn inline_query_starts_once_per_change() {
    let mut c = ComposerState::default();
    assert_eq!(c.set_text("hello".into(), true), None);
    let req = c.set_text("@gif cats".into(), true).unwrap();
    assert_eq!(
        (req.bot_username.as_str(), req.query.as_str()),
        ("gif", "cats")
    );
    assert!(c.inline_query.as_ref().unwrap().loading);
    assert_eq!(c.set_text("@GIF cats".into(), true), None);
    assert!(c.set_text("@gif dogs".into(), true).is_some());
}

#[test]
fn no_inline_query_without_an_open_chat() {
    let mut c = ComposerState::default();
    assert_eq!(c.set_text("@gif cats".into(), false), None);
    assert!(c.inline_query.is_none());
}

#[test]
fn a_new_query_for_the_same_bot_keeps_the_old_results() {
    let mut c = ComposerState::default();
    c.set_text("@gif cats".into(), true);
    c.inline_loaded(response("gif", "cats"));
    c.set_text("@gif cats2".into(), true);
    let iq = c.inline_query.as_ref().unwrap();
    assert!(iq.loading);
    assert_eq!(iq.response.as_ref().unwrap().query, "cats");
    c.set_text("@pic x".into(), true);
    assert!(c.inline_query.as_ref().unwrap().response.is_none());
}

#[test]
fn stale_inline_answers_are_ignored() {
    let mut c = ComposerState::default();
    c.set_text("@gif dogs".into(), true);
    c.inline_loaded(response("gif", "cats"));
    c.inline_failed("gif", "cats", "boom".into());
    let iq = c.inline_query.as_ref().unwrap();
    assert!(iq.loading && iq.response.is_none() && iq.error.is_none());
    c.inline_failed("GIF", "dogs", "boom".into());
    assert_eq!(
        c.inline_query.as_ref().unwrap().error.as_deref(),
        Some("boom")
    );
}

#[test]
fn take_message_clears_reply_and_edit_but_not_on_blank_text() {
    let mut c = ComposerState {
        text: "   ".into(),
        reply_to: Some((7, "quote".into())),
        ..ComposerState::default()
    };
    assert_eq!(c.take_message(false), None);
    assert!(c.reply_to.is_some());
    c.text = " hi ".into();
    c.editing = Some(9);
    assert_eq!(c.take_message(false), Some(("hi".into(), Some(7), Some(9))));
    assert!(c.text.is_empty() && c.reply_to.is_none() && c.editing.is_none());
}

#[test]
fn chat_switch_loads_the_draft_and_closes_everything() {
    let mut c = ComposerState {
        reply_to: Some((1, String::new())),
        editing: Some(2),
        ..ComposerState::default()
    };
    c.picker.open = true;
    c.reset_for_chat("draft".into());
    assert_eq!(c.text, "draft");
    assert!(c.reply_to.is_none() && c.editing.is_none() && !c.picker.open);
}
