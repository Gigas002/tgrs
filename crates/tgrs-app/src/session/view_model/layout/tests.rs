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
    h.act(Action::Open(Open::Profile(1)));
    assert_eq!(h.session.panels_at(&usual, Side::Right), [Panel::Info]);
    let panel_mode = panels("[panels.info]\nmode = 'panel'\nside = 'left'\norder = -1");
    h.act(Action::Open(Open::MainMenu));
    let all = [Panel::Info, Panel::Folders, Panel::Chats];
    assert_eq!(h.session.panels_at(&panel_mode, Side::Left), all);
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
    let bar = panels("[panels.status]\nstyle = 'bar'");
    let hidden_bar = panels("[panels.status]\nstyle = 'bar'\nvisible = false");
    h.session.set_status("Sent", false);
    assert!(h.session.status_shown(&bar).is_some());
    assert!(h.session.status_shown(&hidden_bar).is_none());
    h.session.set_status("Not sent", true);
    assert!(h.session.status_shown(&hidden_bar).is_some());

    // Default style is toast: status_shown is None and status_toast carries the notice.
    let toast = panels("");
    assert!(h.session.status_shown(&toast).is_none());
    assert!(h.session.status_toast(&toast, 1000.0).is_some());
}

#[test]
fn a_floating_notice_is_over_the_messages_if_they_are_in_view() {
    let mut h = Harness::new();
    let usual = panels("");
    h.session.set_status("Sent", false);
    let at = |h: &Harness, width| h.session.status_toast(&usual, width).unwrap().0;
    assert_eq!(at(&h, 1000.0), ToastAt::Messages);
    // Only the list of chats has the place
    assert_eq!(at(&h, 400.0), ToastAt::Window);
    // They are behind Settings
    h.act(Action::Open(Open::MainMenu));
    assert_eq!(at(&h, 1000.0), ToastAt::Window);
    h.act(Action::CloseOverlay);
    let middle = panels("[panels.status]\nplace = 'middle'");
    let (at_middle, _) = h.session.status_toast(&middle, 1000.0).unwrap();
    assert_eq!(at_middle, ToastAt::Middle);
    h.session.store.set_open_chat_id_i64(0);
    assert_eq!(at(&h, 1000.0), ToastAt::Window);
}

#[test]
fn modal_info_mode_keeps_profiles_in_side_column_and_others_in_modal() {
    let mut h = Harness::new();
    let modal = panels("");
    h.act(Action::Open(Open::MainMenu));
    assert!(h.session.modal_overlay(&modal));
    assert_eq!(h.session.panels_at(&modal, Side::Right), []);

    h.act(Action::Open(Open::Profile(1)));
    assert!(!h.session.modal_overlay(&modal));
    assert_eq!(h.session.panels_at(&modal, Side::Right), [Panel::Info]);
}

#[test]
fn panel_splitter_widths_clamp_to_tdesktop_bounds_and_reset() {
    let mut h = Harness::new();
    let usual = panels("");
    assert_eq!(
        h.session.panel_width(&usual, Panel::Chats),
        usual.get(Panel::Chats).size
    );

    h.act(Action::ResizePanel {
        panel: Panel::Chats,
        width: 900.0,
    });
    assert_eq!(h.session.panel_width(&usual, Panel::Chats), 540.0);

    h.act(Action::ResizePanel {
        panel: Panel::Chats,
        width: 100.0,
    });
    assert_eq!(h.session.panel_width(&usual, Panel::Chats), 220.0);

    h.act(Action::ResizePanel {
        panel: Panel::Info,
        width: 200.0,
    });
    assert_eq!(h.session.panel_width(&usual, Panel::Info), 292.0);

    h.act(Action::ResizePanel {
        panel: Panel::Folders,
        width: 96.0,
    });
    assert_eq!(h.session.panel_width(&usual, Panel::Folders), 96.0);

    h.act(Action::ResetPanelSizes);
    assert_eq!(
        h.session.panel_width(&usual, Panel::Chats),
        usual.get(Panel::Chats).size
    );
}

#[test]
fn adaptive_narrow_mode_switches_between_sidebar_and_chat_stack() {
    let mut h = Harness::new();
    let usual = panels("");
    assert!(!h.session.is_narrow(1024.0));
    assert!(h.session.is_narrow(520.0));

    // Initially in narrow sidebar view: shows folders + chats, hides chat pane.
    assert_eq!(
        h.session.adaptive_panels_at(&usual, Side::Left, 520.0),
        [Panel::Folders, Panel::Chats]
    );
    assert!(!h.session.show_chat_pane(520.0));
    assert!(!h.session.show_narrow_back(520.0));

    // Selecting a chat switches narrow stack to the chat pane with a Back button.
    h.act(Action::OpenChat(1));
    assert_eq!(h.session.adaptive_panels_at(&usual, Side::Left, 520.0), []);
    assert!(h.session.show_chat_pane(520.0));
    assert!(h.session.show_narrow_back(520.0));

    // NarrowBack returns to the sidebar cleanly.
    h.act(Action::NarrowBack);
    assert_eq!(
        h.session.adaptive_panels_at(&usual, Side::Left, 520.0),
        [Panel::Folders, Panel::Chats]
    );
    assert!(!h.session.show_chat_pane(520.0));
    assert!(!h.session.show_narrow_back(520.0));
}
