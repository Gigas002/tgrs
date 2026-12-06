use super::*;
use crate::{
    app::action::Action,
    ui::{component_traits::Component, tests::popup_text},
};

#[test]
fn a_closed_menu_shows_nothing() {
    let menu = LeaderMenu::new(crate::ui::tests::create_test_app_context());
    assert!(build(&menu).is_none());
}

#[test]
fn the_entries_name_their_keys() {
    let mut menu = LeaderMenu::new(crate::ui::tests::create_test_app_context());
    menu.update(Action::ShowLeaderMenu);
    let vm = build(&menu).unwrap();
    let (title, rows) = popup_text(&vm);
    assert_eq!(title, "Space");
    assert_eq!(rows.len(), menu.entries().len());
    assert_eq!(
        rows[0],
        format!(
            "> {} {}",
            menu.entries()[0].key,
            menu.entries()[0].description
        )
    );
}
