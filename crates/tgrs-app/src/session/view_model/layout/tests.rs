use super::*;
use crate::{
    session::{Action, Open, test_support::Harness},
    theme,
};

fn panels(toml: &str) -> Panels {
    let nowhere = std::path::Path::new("");
    let (theme, warnings) = theme::parse(&toml::from_str(toml).unwrap(), nowhere, nowhere);
    assert_eq!(warnings, [""; 0]);
    theme.panels
}

const HIDDEN: &str = "folders.visible = false\nchats.visible = false\nheader.visible = false\n\
                      composer.visible = false\nstatus.visible = false";

#[test]
fn what_opens_beside_the_chat_is_there_while_open() {
    let mut h = Harness::new();
    let usual = panels("");
    assert_eq!(h.session.panels_at(&usual, Side::Right), []);
    h.act(Action::Open(Open::MainMenu));
    assert_eq!(h.session.panels_at(&usual, Side::Right), [Panel::Info]);
    let left = panels("[panels.info]\nside = 'left'\norder = -1");
    let all = [Panel::Info, Panel::Folders, Panel::Chats];
    assert_eq!(h.session.panels_at(&left, Side::Left), all);
}

#[test]
fn a_hidden_panel_shows_what_was_asked_for() {
    let mut h = Harness::new();
    let hidden = panels(&format!("[panels]\n{HIDDEN}"));
    assert_eq!(h.session.panels_at(&hidden, Side::Left), []);
    assert_eq!(h.session.panels_at(&hidden, Side::Top), [Panel::Pinned]);
    h.session.timeline.selected.insert(4);
    let top = [Panel::Header, Panel::Pinned];
    assert_eq!(h.session.panels_at(&hidden, Side::Top), top);
    h.session.sidebar.forum_chat_id = Some(1);
    assert_eq!(h.session.panels_at(&hidden, Side::Left), [Panel::Chats]);
    // The topics are in the place of the folders and the chats
    assert_eq!(h.session.panels_at(&panels(""), Side::Left), [Panel::Chats]);
}

#[test]
fn a_hidden_status_bar_still_tells_what_went_wrong() {
    let mut h = Harness::new();
    let hidden = panels("[panels.status]\nvisible = false");
    h.session.set_status("Sent", false);
    assert!(h.session.status_shown(&panels("")).is_some());
    assert!(h.session.status_shown(&hidden).is_none());
    h.session.set_status("Not sent", true);
    assert!(h.session.status_shown(&hidden).is_some());

    let toast = panels("[panels.status]\nstyle = 'toast'");
    assert!(h.session.status_shown(&toast).is_none());
    assert!(h.session.status_toast(&toast).is_some());
}

#[test]
fn modal_info_mode_keeps_profiles_in_side_column_and_others_in_modal() {
    let mut h = Harness::new();
    let modal = panels("[panels.info]\nmode = 'modal'");
    h.act(Action::Open(Open::MainMenu));
    assert!(h.session.modal_overlay(&modal));
    assert_eq!(h.session.panels_at(&modal, Side::Right), []);

    h.act(Action::Open(Open::Profile(1)));
    assert!(!h.session.modal_overlay(&modal));
    assert_eq!(h.session.panels_at(&modal, Side::Right), [Panel::Info]);
}
