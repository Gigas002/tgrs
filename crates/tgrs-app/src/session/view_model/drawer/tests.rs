use tgrs_core::model::{
    Audience, ChatSettings, Exception, NotificationScope, NotificationSettings, PrivacyRules,
    PrivacySetting, PrivacySettings, Reaction, ScopeSettings, SessionEntry, StorageUsage,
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
fn main_menu_rows_navigate_categorized_settings_and_overlays() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::MainMenu));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.title, "Menu");
    let settings = d.rows.iter().find(|r| r.title == "Settings").unwrap();
    h.act(settings.action.clone().unwrap());

    let root = h.session.drawer_vm().unwrap();
    assert_eq!(root.title, "Settings");
    assert!(root.back.is_some());
    let privacy = root
        .rows
        .iter()
        .find(|r| r.title == "Privacy & security")
        .unwrap();
    h.act(privacy.action.clone().unwrap());

    let priv_page = h.session.drawer_vm().unwrap();
    assert_eq!(priv_page.title, "Privacy & security");
    assert!(priv_page.back.is_some());
    let sessions = priv_page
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
    assert!(h.session.drawer_vm().unwrap().back.is_some());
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
    assert_eq!(
        d.bulk.as_ref().map(|b| b.title.as_str()),
        Some("Terminate all other sessions")
    );
    assert_eq!(d.rows.len(), 2);
    assert!(d.rows[0].action.is_none() && d.rows[0].subtitle.ends_with("current"));
    assert!(matches!(
        &d.rows[1].action,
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
    assert!(d.notice.is_none() && d.bulk.unwrap().title.starts_with("Clear all cache"));
}

#[test]
fn forward_picker_filters_and_toggles() {
    let mut h = Harness::new();
    h.act(Action::Message(MessageOp::Forward, 1));
    h.act(Action::SetOverlayInput("des".into()));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(titles(&d), ["UI Design Notes", "Drop media captions"]);
    let copy = d.bulk.unwrap();
    assert_eq!(copy.icon, Some(Icon::CheckboxOff));
    h.act(copy.action.unwrap());
    let copy = h.session.drawer_vm().unwrap().bulk.unwrap();
    assert_eq!(copy.icon, Some(Icon::CheckboxOn));
}

#[test]
fn privacy_offers_the_open_chats_person_as_an_exception() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Privacy));
    let rules = PrivacyRules {
        audience: Audience::Contacts,
        ..PrivacyRules::default()
    };
    h.act(Action::Backend(BackendEvent::PrivacyLoaded(
        PrivacySettings {
            rules: vec![(PrivacySetting::LastSeen, rules)],
            show_read_date: true,
        },
    )));
    let d = h.session.drawer_vm().unwrap();
    // The read time has none
    assert!(d.rows[0].sides.is_empty());
    let sides = &d.rows[1].sides;
    let labels: Vec<_> = sides.iter().map(|s| (&*s.label, s.active)).collect();
    assert_eq!(
        labels,
        [
            ("Always Alice", false),
            ("Never Alice", false),
            ("No exception", true)
        ]
    );
    let fx = h.act(sides[1].action.clone());
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::SetPrivacyRules(PrivacySetting::LastSeen, rules)]
            if rules.exception(CHAT_ALICE) == Some(Exception::Never)
    ));
}

#[test]
fn our_own_reactions_are_marked_and_come_first() {
    let mut h = Harness::new();
    let own = Reaction {
        emoji: "🔥".into(),
        count: 1,
        chosen: true,
    };
    h.session.timeline.messages[0].set_reactions(vec![own]);
    let id = h.session.timeline.messages[0].id();
    h.act(Action::Backend(BackendEvent::ReactionsLoaded {
        chat_id: CHAT_ALICE,
        message_id: id,
        emojis: vec!["👍".into(), "🔥".into()],
    }));
    let d = h.session.drawer_vm().unwrap();
    let shown: Vec<_> = d.tabs.iter().map(|t| (&*t.label, t.active)).collect();
    assert_eq!(shown, [("🔥", true), ("👍", false)]);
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
    assert_eq!(
        h.session.drawer_vm().unwrap().lines.len(),
        shortcuts().len()
    );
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

/// For a theme that gives each setting one line (`[panels.info] rows = "plain"`).
#[test]
fn a_setting_says_all_there_is_to_know_in_one_line_as_well() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Settings(SettingsPage::Root)));
    let d = h.session.drawer_vm().unwrap();
    assert!(!d.me.unwrap().profile.name.is_empty());
    assert!(d.rows.iter().all(|row| row.explained));
    assert!(d.rows[0].divided && !d.rows[1].divided);
    let row = |title: &str| {
        let d = h.session.drawer_vm().unwrap();
        d.rows.into_iter().find(|row| row.title == title).unwrap()
    };
    let ctrl_enter = row("Send with Ctrl+Enter");
    assert_eq!(ctrl_enter.on, Some(false));
    let log_out = row("Log out");
    assert!(log_out.danger && log_out.value.is_empty());
    h.act(ctrl_enter.action.unwrap());
    h.act(log_out.action.unwrap());
    let row = |title: &str| {
        let d = h.session.drawer_vm().unwrap();
        d.rows.into_iter().find(|row| row.title == title).unwrap()
    };
    assert_eq!(row("Send with Ctrl+Enter").on, Some(true));
    // That it has to be clicked again isn't only in the explanation
    let log_out = row("Log out");
    assert!(!log_out.value.is_empty());
    assert_eq!(log_out.value, log_out.subtitle);
}

#[test]
fn settings_go_back_to_a_main_menu_that_is_still_there() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Settings(SettingsPage::Root)));
    assert!(h.session.drawer_vm().unwrap().back.is_some());
    h.session.config.menus.main = Main::Drawer;
    assert!(h.session.drawer_vm().unwrap().back.is_none());
}
