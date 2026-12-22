use tgrs_core::model::{Audience, PrivacyRules, SessionEntry, StorageUsage};

use super::*;
use crate::{
    bridge::{GuiEvent, demo::CHAT_ALICE},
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
    assert!(matches!(fx.commands.as_slice(), [GuiCommand::LoadSessions]));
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
    h.act(Action::Backend(GuiEvent::SessionsLoaded(vec![
        entry(1, true),
        entry(2, false),
    ])));
    let d = h.session.drawer_vm().unwrap();
    assert_eq!(d.rows.len(), 3);
    assert!(d.rows[1].action.is_none() && d.rows[1].subtitle.ends_with("current"));
    assert!(matches!(
        d.rows[2].action,
        Some(Action::Command(GuiCommand::TerminateSession(2)))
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
    h.act(Action::Backend(GuiEvent::StorageLoaded(StorageUsage {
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
    assert_eq!(d.rows[0].checked, Some(false));
    h.act(d.rows[0].action.clone().unwrap());
    assert_eq!(h.session.drawer_vm().unwrap().rows[0].checked, Some(true));
}

#[test]
fn profile_shows_header_tabs_and_quick_actions() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    let d = h.session.drawer_vm().unwrap();
    let p = d.profile.unwrap();
    assert_eq!(p.chat_id, CHAT_ALICE);
    assert_eq!(p.buttons[1].label, "Unpin");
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
fn privacy_audiences_cycle() {
    let rules = PrivacyRules {
        audience: Audience::Nobody,
        ..PrivacyRules::default()
    };
    assert_eq!(next_audience(rules).audience, Audience::Everybody);
}
