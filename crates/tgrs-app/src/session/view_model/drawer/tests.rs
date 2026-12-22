use tgrs_core::model::{
    Audience, ChatSettings, NotificationScope, NotificationSettings, PrivacyRules, PrivacySetting,
    PrivacySettings, ScopeSettings, SessionEntry, StorageUsage,
};

use super::*;
use crate::{
    bridge::{BackendEvent, demo::CHAT_ALICE},
    session::{Action, test_support::Harness},
};

fn titles(d: &DrawerVm) -> Vec<String> {
    d.rows.iter().map(|r| r.title.clone()).collect()
}

#[test]
fn no_overlay_no_drawer() {
    assert!(Harness::new().session.drawer_vm().is_none());
}

#[test]
fn main_menu_rows_open_their_overlays() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::MainMenu));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.title, "Menu");
    let sessions = d
        .rows
        .iter()
        .find(|r| r.title == "Active sessions")
        .unwrap();
    let fx = h.act(sessions.action.clone().unwrap());
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::LoadSessions]
    ));
    assert!(matches!(h.session.overlay, Overlay::Sessions { .. }));
}

#[test]
fn sessions_cannot_terminate_the_current_one() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Sessions));
    let entry = |id, current| SessionEntry {
        id,
        is_current: current,
        application: "tgrs".into(),
        device: "pc".into(),
        location: "here".into(),
        last_active: "now".into(),
        ..SessionEntry::default()
    };
    h.act(Action::Backend(BackendEvent::SessionsLoaded(vec![
        entry(1, true),
        entry(2, false),
    ])));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows.len(), 3);
    assert!(d.rows[1].action.is_none() && d.rows[1].subtitle.ends_with("current"));
    assert!(matches!(
        &d.rows[2].action,
        Some(Action::Confirm { action, .. })
            if matches!(**action, Action::Command(BackendCommand::TerminateSession { id: 2, .. }))
    ));
}

#[test]
fn storage_loads_then_lists_chats() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Storage));
    assert_eq!(
        h.session.drawer_vm().unwrap().notice.as_deref(),
        Some("Loading…")
    );
    h.act(Action::Backend(BackendEvent::StorageLoaded(StorageUsage {
        files_size: 2048,
        file_count: 3,
        ..StorageUsage::default()
    })));
    let d = h.session.drawer_vm().unwrap();
    assert!(d.notice.is_none() && d.rows[0].title.starts_with("Clear all cache"));
}

#[test]
fn forward_picker_filters_and_toggles() {
    let mut h = Harness::new();
    h.act(Action::Message(MessageOp::Forward, 1));
    h.act(Action::SetOverlayInput("des".into()));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(
        titles(&d),
        ["Hide sender name (send as copy)", "UI Design Notes"]
    );
    assert_eq!(d.rows[0].icon, Some(Icon::CheckboxOff));
    h.act(d.rows[0].action.clone().unwrap());
    assert_eq!(
        h.session.drawer_vm().unwrap().rows[0].icon,
        Some(Icon::CheckboxOn)
    );
}

#[test]
fn profile_shows_header_tabs_and_quick_actions() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    let d = h.session.drawer_vm().unwrap();
    let p = d.profile.unwrap();
    assert_eq!(p.chat_id, CHAT_ALICE);
    assert!(p.buttons.iter().any(|b| b.label == "Unpin"));
    assert_eq!(d.tabs.iter().filter(|t| t.active).count(), 1);
    assert_eq!(d.notice.as_deref(), Some("Loading…"));
}

#[test]
fn command_guide_lists_shortcuts() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::CommandGuide));
    assert_eq!(h.session.drawer_vm().unwrap().lines.len(), SHORTCUTS.len());
}

#[test]
fn opening_the_same_profile_again_closes_it() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    assert!(h.session.drawer_vm().is_none());
}

#[test]
fn privacy_cycles_only_through_what_the_setting_takes() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Privacy));
    let contacts = PrivacyRules {
        audience: Audience::Contacts,
        always_users: vec![1, 2],
        ..PrivacyRules::default()
    };
    h.act(Action::Backend(BackendEvent::PrivacyLoaded(
        PrivacySettings {
            rules: vec![
                (PrivacySetting::FindByPhoneNumber, contacts.clone()),
                (PrivacySetting::LastSeen, contacts),
            ],
            show_read_date: true,
        },
    )));
    let d = h.session.drawer_vm().unwrap();
    let next = |i: usize| match &d.rows[i].action {
        Some(Action::Command(BackendCommand::SetPrivacyRules(_, r))) => r.audience,
        other => panic!("{other:?}"),
    };
    assert_eq!(d.rows[1].subtitle, "My contacts (+2)");
    assert_eq!(next(1), Audience::Everybody);
    assert_eq!(next(2), Audience::Nobody);
}

#[test]
fn chat_notification_settings_come_first_and_fall_back_to_the_scope() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::NotificationSettings(Some(CHAT_ALICE))));
    h.act(Action::Backend(BackendEvent::NotificationSettingsLoaded(
        NotificationSettings {
            scopes: vec![ScopeSettings {
                scope: NotificationScope::PrivateChats,
                alerts: true,
                preview: false,
                mentions: false,
                pinned_messages: false,
            }],
            chat: Some(ChatSettings {
                chat_id: CHAT_ALICE,
                title: "Alice".into(),
                scope: NotificationScope::PrivateChats,
                alerts: Some(false),
                preview: None,
                mentions: None,
                pinned_messages: None,
            }),
        },
    )));
    let d = h.session.drawer_vm().unwrap();
    let on = Some(Icon::CheckboxOn);
    let on: Vec<_> = d.rows.iter().map(|r| r.icon == on).collect();
    assert_eq!(on, [false, false, true, false]);
    assert!(matches!(
        d.rows[0].action,
        Some(Action::Command(BackendCommand::SetNotificationOption {
            target: NotificationTarget::Chat(CHAT_ALICE),
            option: NotificationOption::Alerts,
            value: Some(true),
            chat_id: Some(CHAT_ALICE),
        }))
    ));
}

#[test]
fn a_search_says_how_far_it_is() {
    let mut h = Harness::new();
    h.act(Action::OpenChat(CHAT_ALICE));
    h.act(Action::Open(Open::SearchMessages));
    let notice = |h: &Harness| h.session.drawer_vm().unwrap().notice;
    assert_eq!(notice(&h), None);
    h.act(Action::SetOverlayInput("crab".into()));
    h.act(Action::SubmitOverlay);
    assert_eq!(notice(&h).as_deref(), Some("Searching…"));
    h.act(Action::Backend(BackendEvent::SearchResults(Vec::new())));
    assert_eq!(notice(&h).as_deref(), Some("Nothing found"));
}
