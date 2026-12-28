use tgrs_core::model::{MessageContentType, TextSpan, TextStyle};

use super::*;
use crate::session::{Action, MessageOp, test_support::Harness};

fn vm(h: &Harness, id: i64) -> MessageVm {
    let msg = h.session.timeline.message(id).unwrap().clone();
    h.session.message_vm(&msg, false, true, true)
}

#[test]
fn outgoing_and_incoming_messages() {
    let h = Harness::new();
    let mine = vm(&h, 2);
    assert!(mine.outgoing && !mine.show_sender && !mine.avatar_column);
    assert!(mine.meta.ends_with('✓'));
    let theirs = vm(&h, 1);
    assert!(!theirs.outgoing && theirs.show_sender && theirs.show_avatar);
    assert_eq!(theirs.read, ReadMark::None);
    assert!(theirs.text.text.starts_with("Hey!"));
    assert!(theirs.text.runs.is_empty());
}

#[test]
fn the_time_of_day_shows_however_old_a_message_is() {
    let h = Harness::new();
    let mut old = MessageEntry::plain(1, TdMessageSender::User(2), "hi", 0);
    let clock = tgrs_core::model::local_time(0)
        .strftime("%H:%M")
        .to_string();
    let vm = |h: &Harness, m: &MessageEntry| h.session.message_vm(m, true, false, false);
    let shown = vm(&h, &old);
    assert_eq!(shown.time, clock);
    assert_ne!(shown.meta, clock);
    assert!(shown.grouped && !shown.last_in_group);
    old.set_is_edited(true);
    assert_eq!(vm(&h, &old).time, format!("edited {clock}"));
}

#[test]
fn selection_highlight_and_spoilers_show() {
    let mut h = Harness::new();
    h.act(Action::ToggleSelect(1));
    h.act(Action::JumpTo {
        message_id: 1,
        from: None,
    });
    let v = vm(&h, 1);
    assert!(v.selected && v.highlighted && v.spoiler_revealed);
    h.act(Action::Message(MessageOp::ToggleSpoiler, 1));
    assert!(h.session.timeline.revealed_spoilers.contains(&1));
}

#[test]
fn text_runs_cover_styled_spans() {
    let content = vec![
        vec![
            TextSpan::plain("a "),
            TextSpan::styled(
                "bold",
                TextStyle {
                    bold: true,
                    ..TextStyle::default()
                },
            ),
        ],
        vec![TextSpan::plain("x")],
    ];
    let msg = MessageEntry::from_parts(
        1,
        TdMessageSender::User(1),
        content,
        MessageContentType::Text,
        None,
        None,
        0,
        false,
        false,
        Vec::new(),
        true,
    );
    let t = text_vm(&msg);
    assert_eq!(t.text, "a bold\nx");
    assert_eq!(t.runs.len(), 1);
    assert_eq!(&t.text[t.runs[0].range.clone()], "bold");
}

#[test]
fn media_box_fits_and_has_a_floor() {
    let (sw, sh) = media_box(512, 512, true, 340.0);
    assert!(sw <= 180.0 && sh <= 180.0);
    let (pw, ph) = media_box(1920, 1080, false, 340.0);
    assert!(pw <= 340.0 && ph <= 280.0 && pw > ph);
    assert_eq!(media_box(0, 0, false, 340.0), (260.0, 190.0));
    assert_eq!(media_box(10, 1000, false, 340.0).0, 64.0);
    assert_eq!(media_box(1920, 1080, false, 480.0), (480.0, 270.0));
    assert_eq!(media_box(0, 0, false, 120.0).0, 120.0);
}
