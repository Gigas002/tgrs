use super::*;
use crate::{
    bridge::demo::{CHAT_ALICE, CHAT_ARCHIVE},
    session::test_support::Harness,
    theme::{
        Theme,
        panels::{Panel, Side},
    },
};

fn icons(buttons: &[ButtonVm]) -> Vec<Option<Icon>> {
    buttons.iter().map(|b| b.icon).collect()
}

#[test]
fn a_button_with_nothing_to_do_is_left_out() {
    let mut h = Harness::new();
    let theme = Theme::default();
    let header = &theme.panels.get(Panel::Header).right;
    // Alice's chat has no topics
    let shown = h.session.buttons_vm(header);
    let expected = [Icon::Search, Icon::Pin, Icon::Info, Icon::More].map(Some);
    assert_eq!(icons(&shown), expected);
    assert!(shown.iter().all(|b| !b.active));

    h.act(Action::Open(Open::SearchMessages));
    assert!(h.session.buttons_vm(header)[0].active);
    h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    let active = h.session.buttons_vm(header).into_iter().map(|b| b.active);
    assert_eq!(active.collect::<Vec<_>>(), [false, false, true, false]);

    h.backend_opens(0);
    assert_eq!(h.session.buttons_vm(header), []);
    let folders = &theme.panels.get(Panel::Folders).left;
    assert_eq!(icons(&h.session.buttons_vm(folders)), [Some(Icon::Menu)]);
    h.act(Action::Open(Open::MainMenu));
    assert!(h.session.buttons_vm(folders)[0].active);
    assert_eq!(theme.panels.get(Panel::Folders).side, Side::Left);
}

#[test]
fn a_theme_changes_what_a_button_shows() {
    let mut h = Harness::new();
    let button = |icon, text: Option<&str>| Button {
        kind: Kind::BuiltIn(BuiltIn::Silent),
        icon,
        text: text.map(str::to_owned),
        when: When::Always,
    };
    let own = h.session.button_vm(&button(None, None)).unwrap();
    assert_eq!((own.icon, own.active), (Some(Icon::Bell), false));
    h.act(Action::ToggleSilent);
    let own = h.session.button_vm(&button(None, None)).unwrap();
    assert_eq!((own.icon, own.active), (Some(Icon::BellOff), true));
    let text = h.session.button_vm(&button(None, Some("Silent"))).unwrap();
    assert_eq!((text.icon, text.active), (None, true));
    let both = h
        .session
        .button_vm(&button(Some(Icon::Lock), Some("Silent")));
    assert_eq!(both.unwrap().icon, Some(Icon::Lock));
}

#[test]
fn a_button_of_the_user_runs_its_action() {
    let h = Harness::new();
    let button = Button {
        kind: Kind::Action(Box::new(Action::ToggleArchiveFolder)),
        icon: Some(Icon::FolderArchive),
        text: None,
        when: When::Always,
    };
    let vm = h.session.button_vm(&button).unwrap();
    assert_eq!(vm.press, Press::Do(Box::new(Action::ToggleArchiveFolder)));
    assert!(!vm.main);
}

#[test]
fn a_button_waits_until_it_is_time() {
    let mut h = Harness::new();
    let button = |kind, when| Button {
        kind: Kind::BuiltIn(kind),
        icon: None,
        text: None,
        when,
    };
    let send = button(BuiltIn::Send, When::Typed);
    let main = |h: &Harness| h.session.button_vm(&send).unwrap().main;
    assert!(!main(&h));
    h.act(Action::SetComposerText("Hello".to_owned()));
    assert!(main(&h));

    let silent = button(BuiltIn::Silent, When::Channel);
    assert_eq!(h.session.button_vm(&silent), None);
    h.backend_opens(CHAT_ARCHIVE);
    assert!(h.session.button_vm(&silent).is_some());
}
