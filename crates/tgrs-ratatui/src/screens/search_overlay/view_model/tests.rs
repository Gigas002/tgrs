use super::*;
use crate::{
    app::action::Action,
    ui::{
        component_traits::Component,
        tests::{create_mock_message, create_test_app_context},
    },
};

#[test]
fn a_closed_overlay_shows_nothing() {
    assert!(build(&SearchOverlay::new(create_test_app_context())).is_none());
}

#[test]
fn the_query_shows_with_its_cursor_and_the_results_on_one_line() {
    let mut overlay = SearchOverlay::new(create_test_app_context());
    overlay.update(Action::ShowSearchOverlay);
    overlay.query = "rust".to_owned();
    overlay.update(Action::SearchResults(vec![
        create_mock_message(1, "first\n\nsecond"),
        create_mock_message(2, &"x".repeat(60)),
    ]));
    let vm = build(&overlay).unwrap();
    assert_eq!(vm.query, "rust_");
    assert_eq!(vm.results[0].preview, "first · second");
    assert_eq!(vm.results[1].preview, format!("{}…", "x".repeat(47)));
}
