use std::path::Path;

use tgrs_core::model::{MessageEntry, TdMessageSender};

use super::*;
use crate::{
    bridge::demo::CHAT_ALICE,
    session::{Action, Part, test_support::Harness},
    theme::parse,
};

#[test]
fn header_names_the_open_chat() {
    let h = Harness::new();
    let vm = h.session.chat_vm(true).unwrap();
    assert_eq!(
        (vm.header.chat_id, vm.header.title.as_str()),
        (CHAT_ALICE, "Alice")
    );
    assert!(!vm.is_group);
    assert!(vm.selection.is_none());
    assert!(!vm.corner.down);
    assert!(h.session.chat_vm(false).unwrap().corner.down);
}

#[test]
fn unread_messages_bring_the_button_to_the_end_sooner() {
    let h = Harness::new();
    for (unread, within) in [(0, [480.0, 10.0]), (1, [24.0, 10.0])] {
        let mut chats = h.session.store.chats();
        chats.get_mut(&CHAT_ALICE).unwrap().unread_count = unread;
        drop(chats);
        let is = [480.0, 10.0].map(|after| h.session.end_within(after));
        assert_eq!(is, within, "{unread} unread");
    }
}

#[test]
fn the_buttons_in_the_corner_are_as_the_theme_says() {
    let corner = CornerVm {
        mentions: 2,
        reactions: 0,
        unread: 7,
        down: true,
        can_return: true,
    };
    let shown = |corner: &CornerVm, look| {
        let buttons = corner.buttons(look).into_iter();
        buttons
            .map(|button| (button.face, button.accent, button.count))
            .collect::<Vec<_>>()
    };
    let icon = CornerFace::Icon;
    assert_eq!(
        shown(&corner, CornerButtons::Signs),
        [
            (icon(Icon::Return), true, 0),
            (CornerFace::Sign("@"), false, 2)
        ]
    );
    // What it returns to is told by no sign there
    assert_eq!(
        shown(&corner, CornerButtons::Icons),
        [
            (icon(Icon::DownLight), false, 7),
            (icon(Icon::MentionLight), false, 2)
        ]
    );
    let corner = CornerVm {
        reactions: 1,
        mentions: 0,
        down: false,
        ..corner
    };
    let heart = (CornerFace::Sign("♥"), true, 1);
    assert_eq!(shown(&corner, CornerButtons::Signs), [heart]);
}

#[test]
fn a_theme_says_how_a_status_begins() {
    let mut h = Harness::new();
    let status = |h: &Harness| h.session.chat_vm(true).unwrap().header.subtitle;
    assert_eq!(status(&h), "Online");
    let (theme, _) = parse(
        &"[chat]\nstatuses = 'small'".parse().unwrap(),
        Path::new(""),
        Path::new(""),
    );
    h.session.config = h.session.config.drawing(Part::ALL, &theme);
    assert_eq!(status(&h), "online");
}

#[test]
fn selection_replaces_the_header_actions() {
    let mut h = Harness::new();
    h.act(Action::ToggleSelect(1));
    h.act(Action::ToggleSelect(2));
    let bar = h.session.chat_vm(true).unwrap().selection.unwrap();
    let shown = |look| {
        let buttons = bar.buttons(look).into_iter().chain([bar.cancel(look)]);
        let told = buttons.map(|button| match button.count {
            Some(count) => format!("{} {}|{count}", button.op.name(), button.label),
            None => format!("{} {}", button.op.name(), button.label),
        });
        told.collect::<Vec<_>>()
    };
    assert_eq!(
        shown(SelectionBar::Chips),
        [
            "forward Forward (2)",
            "copy Copy (2)",
            "delete Delete (2)",
            "cancel Cancel"
        ]
    );
    // Copying has its shortcut
    assert_eq!(
        shown(SelectionBar::Filled),
        ["forward FORWARD|2", "delete DELETE|2", "cancel CANCEL"]
    );
    let forwards = &bar.buttons(SelectionBar::Filled)[0];
    assert_eq!(forwards.op.action(), Action::ForwardSelected);
}

#[test]
fn rows_map_to_view_models() {
    let h = Harness::new();
    assert!(matches!(h.session.row_vm(0, false), Some(RowVm::Day(_))));
    let messages = (0..h.session.timeline.rows.len())
        .filter_map(|i| h.session.row_vm(i, false))
        .filter(|r| matches!(r, RowVm::Message(_)))
        .count();
    assert_eq!(messages, 5);
    assert!(h.session.row_vm(999, false).is_none());
}

#[test]
fn a_day_in_full_has_its_year_when_it_is_long_ago() {
    let mut h = Harness::new();
    let day = |h: &Harness| h.session.day_in_full(0).unwrap();
    // The harness's clock stands on 2026-12-15
    let at = |h: &mut Harness, unix: i32| {
        let sender = TdMessageSender::User(2);
        h.session.timeline.messages = vec![MessageEntry::plain(1, sender, "hi", unix)];
        h.session.timeline.rows = vec![
            TimelineRow::DateDivider(String::new()),
            TimelineRow::Message {
                msg_index: 0,
                album_indices: Vec::new(),
                is_grouped: false,
                is_last_in_group: true,
            },
        ];
    };
    const DAY: i32 = 86_400;
    at(&mut h, 1_797_314_400 - 9 * DAY);
    assert_eq!(day(&h), "December 6");
    at(&mut h, 1_797_314_400 - 365 * DAY);
    assert_eq!(day(&h), "December 15, 2025");
    at(&mut h, 1_797_314_400 + 30 * DAY);
    assert_eq!(day(&h), "January 14");
    assert_eq!(h.session.day_in_full(2), None);
}

#[test]
fn a_theme_writes_days_in_full() {
    let mut h = Harness::new();
    assert!(matches!(h.session.row_vm(0, false), Some(RowVm::Day(day)) if day.contains(", 20")));
    let theme = "[chat]\ndates = 'long'".parse().unwrap();
    let (theme, _) = parse(&theme, Path::new(""), Path::new(""));
    h.session.config = h.session.config.drawing(Part::ALL, &theme);
    let day = h.session.day_in_full(0);
    assert!(
        matches!(h.session.row_vm(0, false), Some(RowVm::Day(shown)) if Some(&shown) == day.as_ref())
    );

    // The harness's clock stands on 2026-12-15 at 06:00
    let now = 1_797_314_400;
    let hour = 3600;
    let written = |ago: i32| h.session.format_short_timestamp(now - ago);
    assert_eq!(written(19 * hour), "11:00");
    assert_eq!(written(21 * hour), "Mon");
    assert_eq!(written(24 * 9 * hour), "06.12.26");
}

#[test]
fn unread_label_pluralizes() {
    assert_eq!(unread_label(1), "1 unread message");
    assert_eq!(unread_label(3), "3 unread messages");
}

#[cfg(feature = "sponsored-messages")]
#[test]
fn sponsored_messages_render_report_view_once_and_open_info() {
    use crate::bridge::{BackendCommand, BackendEvent};
    use tgrs_core::model::SponsoredMessage;

    let mut h = Harness::new();
    h.session
        .store
        .set_open_chat_sponsored(vec![SponsoredMessage {
            message_id: 777,
            is_recommended: false,
            can_be_reported: true,
            title: "Sponsor".to_owned(),
            body: "Body".to_owned(),
            button_text: "Visit".to_owned(),
            sponsor_url: "https://t.me/sponsor".to_owned(),
            sponsor_info: "Official ad".to_owned(),
            additional_info: String::new(),
        }]);
    h.act(Action::Backend(BackendEvent::StoreUpdated {
        sidebar: false,
        timeline: true,
    }));

    let last = h.session.timeline.rows.len() - 1;
    let Some(RowVm::Sponsored(vm)) = h.session.row_vm(last, false) else {
        panic!("expected sponsored row at bottom of timeline");
    };
    assert_eq!(vm.badge, "Sponsored");
    assert_eq!(vm.title, "Sponsor");
    assert_eq!(vm.button_text, "Visit");

    // Viewing the row triggers ViewSponsoredMessage exactly once
    let view = h.session.row_shown(last);
    assert_eq!(
        view,
        Some(Action::ViewSponsoredMessage {
            chat_id: CHAT_ALICE,
            message_id: 777,
        })
    );
    let fx = h.act(view.unwrap());
    assert!(fx.commands.contains(&BackendCommand::ViewSponsoredMessage {
        chat_id: CHAT_ALICE,
        message_id: 777,
    }));
    assert!(h.session.row_shown(last).is_none());

    // Clicking sends ClickSponsoredMessage with sponsor URL
    let fx = h.act(Action::ClickSponsoredMessage {
        chat_id: CHAT_ALICE,
        message_id: 777,
    });
    assert!(
        fx.commands
            .contains(&BackendCommand::ClickSponsoredMessage {
                chat_id: CHAT_ALICE,
                message_id: 777,
                url: "https://t.me/sponsor".to_owned(),
            })
    );

    // Opening info shows the SponsoredInfo drawer
    h.act(Action::OpenSponsoredInfo {
        chat_id: CHAT_ALICE,
        message_id: 777,
    });
    let drawer = h.session.drawer_vm().expect("sponsored drawer");
    assert_eq!(drawer.title, "About Sponsored Messages");
    assert!(drawer.lines.iter().any(|l| l == "Official ad"));
}

#[cfg(not(feature = "sponsored-messages"))]
#[test]
fn sponsored_messages_omitted_without_feature() {
    use crate::bridge::BackendEvent;
    use tgrs_core::model::SponsoredMessage;

    let mut h = Harness::new();
    h.session
        .store
        .set_open_chat_sponsored(vec![SponsoredMessage {
            message_id: 777,
            is_recommended: false,
            can_be_reported: true,
            title: "Sponsor".to_owned(),
            body: "Body".to_owned(),
            button_text: "Visit".to_owned(),
            sponsor_url: "https://t.me/sponsor".to_owned(),
            sponsor_info: String::new(),
            additional_info: String::new(),
        }]);
    h.act(Action::Backend(BackendEvent::StoreUpdated {
        sidebar: false,
        timeline: true,
    }));
    let has_sponsored = (0..h.session.timeline.rows.len())
        .filter_map(|i| h.session.row_vm(i, false))
        .any(|r| matches!(r, RowVm::Sponsored(_)));
    assert!(!has_sponsored);
}

/// The strip with these messages pinned, the newest first.
fn pin(h: &mut Harness, ids: &[i64]) -> Option<PinnedStripVm> {
    let message = |id: &i64| h.session.timeline.message(*id).unwrap().clone();
    let pinned = ids.iter().map(message).collect();
    h.session.store.set_open_chat_pinned(pinned);
    h.session.chat_vm(true).unwrap().pinned
}

#[test]
fn a_theme_numbers_pinned_messages_from_the_oldest_on() {
    let mut h = Harness::new();
    let label = |h: &Harness, index: usize| {
        let mut session = h.session.chat_vm(true).unwrap().pinned.unwrap();
        assert_eq!(session.index, index);
        std::mem::take(&mut session.label)
    };
    let labels = |h: &mut Harness, count: usize| -> Vec<String> {
        let next = |index| {
            h.session.timeline.pinned_index = index;
            label(h, index)
        };
        (0..count).map(next).collect()
    };
    pin(&mut h, &[4, 2, 1]);
    let numbered = ["#1", "#2", "#3"].map(|number| format!("Pinned message {number}"));
    assert_eq!(labels(&mut h, 3), numbered);
    h.session.config.pinned = PinnedStrip::Parts;
    let parts = ["Pinned message", "Pinned message #2", "Pinned message #1"];
    assert_eq!(labels(&mut h, 3), parts);
    pin(&mut h, &[4, 1]);
    assert_eq!(labels(&mut h, 2), ["Pinned message", "Previous message"]);
}

#[test]
fn one_pinned_message_can_be_hidden_until_the_next() {
    let mut h = Harness::new();
    assert!(!pin(&mut h, &[1]).unwrap().hides);
    h.session.config.pinned = PinnedStrip::Parts;
    let strip = pin(&mut h, &[1]).unwrap();
    assert!(strip.hides);
    assert_eq!(strip.icon, Icon::Close);
    h.act(Action::HidePinned);
    assert_eq!(pin(&mut h, &[1]), None);
    let strip = pin(&mut h, &[2, 1]).unwrap();
    assert!(!strip.hides);
}
