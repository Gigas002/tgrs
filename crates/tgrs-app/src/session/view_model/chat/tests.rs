use super::*;
use crate::{
    bridge::demo::CHAT_ALICE,
    session::{Action, Open, test_support::Harness},
};

#[test]
fn header_names_the_open_chat() {
    let h = Harness::new();
    let vm = h.session.chat_vm(true).unwrap();
    assert_eq!(
        (vm.header.chat_id, vm.header.title.as_str()),
        (CHAT_ALICE, "Alice")
    );
    assert!(!vm.header.is_forum && !vm.is_group);
    assert!(vm.selection.is_none());
    assert!(!vm.corner.down);
    assert!(h.session.chat_vm(false).unwrap().corner.down);
}

#[test]
fn selection_replaces_the_header_actions() {
    let mut h = Harness::new();
    h.act(Action::ToggleSelect(1));
    h.act(Action::ToggleSelect(2));
    let bar = h.session.chat_vm(true).unwrap().selection.unwrap();
    assert_eq!(bar.forward, "Forward (2)");
    assert_eq!(bar.delete, "Delete (2)");
}

#[test]
fn header_flags_follow_open_overlays() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    let vm = h.session.chat_vm(true).unwrap();
    assert!(vm.header.profile_open && !vm.header.search_open);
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
