use super::*;
use crate::{
    bridge::{
        BackendEvent,
        demo::{CHAT_ALICE, CHAT_RUST},
    },
    session::test_support::Harness,
};

fn in_sections(chat_id: i64) -> Harness {
    let mut h = Harness::new();
    h.session.config.profile = InfoProfile::Sections;
    h.act(Action::Open(Open::Profile(chat_id)));
    h
}

fn labels(buttons: &[CoverButtonVm]) -> Vec<&str> {
    buttons.iter().map(|b| b.label.as_str()).collect()
}

#[test]
fn a_profile_is_in_sections_only_where_the_theme_wants_it() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    assert!(h.session.profile_page_vm().is_none());
}

#[test]
fn a_person_can_be_written_to_muted_and_blocked() {
    let h = in_sections(CHAT_ALICE);
    let vm = h.session.profile_page_vm().unwrap();
    assert_eq!(vm.header.name, "Alice");
    assert_eq!(labels(&vm.buttons), ["Message", "Mute"]);
    let last = vm.options.last().unwrap();
    assert!(last.danger && last.title.starts_with("Block"), "{last:?}");
    assert!(vm.media.is_empty(), "they aren't counted yet");
}

#[test]
fn a_group_is_left_only_when_asked_twice() {
    let mut h = in_sections(CHAT_RUST);
    let leave = |h: &Harness| {
        let vm = h.session.profile_page_vm().unwrap();
        vm.buttons.into_iter().last().unwrap()
    };
    let button = leave(&h);
    assert_eq!(button.label, "Leave");
    assert!(h.act(button.action.clone()).commands.is_empty());
    assert_eq!(leave(&h).label, "Once more");
    assert!(!h.act(button.action).commands.is_empty());
}

#[test]
fn a_kind_of_media_there_are_some_of_is_a_page_of_its_own() {
    let mut h = Harness::new();
    h.session.config.profile = InfoProfile::Sections;
    let fx = h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    // The media themselves aren't loaded before somebody wants to see them
    assert!(matches!(
        fx.commands.as_slice(),
        [
            BackendCommand::LoadProfile(CHAT_ALICE),
            BackendCommand::CountSharedMedia(CHAT_ALICE)
        ]
    ));
    let counts = vec![
        (SharedMediaFilter::Photos, 1),
        (SharedMediaFilter::Videos, 0),
        (SharedMediaFilter::Links, 12),
    ];
    let counted = |chat_id| BackendEvent::SharedMediaCounted {
        chat_id,
        counts: counts.clone(),
    };
    h.act(Action::Backend(counted(CHAT_RUST)));
    assert!(h.session.profile_page_vm().unwrap().media.is_empty());
    h.act(Action::Backend(counted(CHAT_ALICE)));
    let media = h.session.profile_page_vm().unwrap().media;
    let titles: Vec<_> = media.iter().map(|row| row.title.as_str()).collect();
    assert_eq!(titles, ["1 photo", "12 shared links"]);

    // The first is loaded too, though it is the tab the other way to show a profile begins with
    for (row, filter) in [
        (0, SharedMediaFilter::Photos),
        (1, SharedMediaFilter::Links),
    ] {
        let fx = h.act(media[row].action.clone().unwrap());
        assert!(matches!(
            fx.commands.as_slice(),
            [BackendCommand::LoadSharedMedia { filter: of, .. }] if *of == filter
        ));
        assert!(h.session.profile_page_vm().is_none());
        let page = h.session.drawer_vm().unwrap();
        assert_eq!(page.title, filter.label());
        assert!(page.profile.is_none() && page.tabs.is_empty());
        h.act(page.back.unwrap());
        assert!(h.session.profile_page_vm().is_some());
    }
}

#[test]
fn what_is_known_of_somebody_is_told_in_telegrams_order() {
    let h = in_sections(CHAT_ALICE);
    let known = |kind| Profile {
        kind,
        id: 7,
        chat_id: 7,
        usernames: vec!["first".to_owned(), "second".to_owned()],
        phone_number: "10000000000".to_owned(),
        bio: "Words".to_owned(),
        ..Profile::default()
    };
    let fields = |h: &Harness, kind| {
        let fields = h.session.profile_fields(known(kind)).into_iter();
        fields
            .map(|field| format!("{}: {}", field.label, field.value))
            .collect::<Vec<_>>()
    };
    let person = fields(&h, ChatKind::Private);
    assert_eq!(person[0], "Mobile: +10000000000");
    assert_eq!(person[1], "Bio: Words");
    assert_eq!(person[2], "Username, also @second: @first");
    assert_eq!(person[3], "ID: 7");
    let mut h = h;
    h.session.config.hide_ids = true;
    let channel = fields(&h, ChatKind::Channel);
    assert_eq!(channel[0], "Link, also @second: https://t.me/first");
    assert_eq!(channel[1], "Description: Words");
    assert_eq!(channel.len(), 2);
}

#[test]
fn a_theme_can_leave_the_id_out_of_the_other_profile_as_well() {
    let mut h = Harness::new();
    h.act(Action::Open(Open::Profile(CHAT_ALICE)));
    let has_id = |h: &Harness| {
        let fields = h.session.drawer_vm().unwrap().profile.unwrap().fields;
        fields.iter().any(|(label, _)| *label == "ID")
    };
    assert!(has_id(&h));
    h.session.config.hide_ids = true;
    assert!(!has_id(&h));
}
