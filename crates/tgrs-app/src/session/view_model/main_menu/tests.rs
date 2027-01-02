use super::*;
use crate::session::{Action, Open, test_support::Harness};

#[test]
fn a_theme_takes_the_main_menu_out_of_the_overlays() {
    let mut h = Harness::new();
    let panels = crate::theme::Theme::default().panels;
    h.act(Action::Open(Open::MainMenu));
    assert!(h.session.main_menu_vm().is_none());
    assert!(h.session.modal_overlay(&panels));
    h.session.config.menus.main = Main::Drawer;
    assert!(!h.session.modal_overlay(&panels));
    let vm = h.session.main_menu_vm().unwrap();
    assert!(!vm.me.name.is_empty());
    let divided: Vec<_> = vm.rows.iter().map(|row| row.divided).collect();
    assert!(!divided[0] && divided[1], "{divided:?}");
    assert_eq!(divided.iter().filter(|divided| **divided).count(), 1);
    // What it opens is where that is without it
    h.act(Action::Open(Open::Downloads));
    assert!(h.session.main_menu_vm().is_none());
    assert!(h.session.modal_overlay(&panels));
}
