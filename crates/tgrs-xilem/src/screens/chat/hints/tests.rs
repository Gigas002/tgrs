use std::sync::atomic::Ordering;

use tgrs_app::session::Action;
use xilem::masonry::kurbo::Point;

use crate::test_support::Window;

/// The window with an open chat, in whose composer this is typed.
fn typing(text: &str) -> Window {
    let mut window = Window::with_chats();
    window.clicks("Alice");
    window.clicks_at(Point::new(700.0, 775.0));
    window.types(text);
    assert_eq!(window.state.session.composer.text, text);
    window
}

#[test]
fn a_text_goes_on_with_what_is_picked() {
    let mut window = typing("so :fir");
    let offered = window.place("🔥 :fire:").expect("it is offered");
    // Over the composer, which is 50 high
    assert!((700.0..750.0).contains(&offered.y1), "{offered:?}");
    window.clicks("🔥 :fire:");
    assert_eq!(window.state.session.composer.text, "so 🔥 ");
    assert!(window.place("🔥 :fire:").is_none());
    // The next letter comes after it
    window.types("a");
    assert_eq!(window.state.session.composer.text, "so 🔥 a");
}

#[test]
fn the_keys_choose_only_while_there_is_something_to_choose() {
    let mut window = typing(":fir");
    let suggests = |window: &Window| window.state.keys.suggestions.load(Ordering::Relaxed);
    assert!(suggests(&window));
    window.act(Action::AcceptAutocomplete(None));
    assert_eq!(window.state.session.composer.text, "🔥 ");
    assert!(!suggests(&window));
    window.types(":fir");
    assert!(suggests(&window));
    // They are those of what has the focus now
    window.clicks("Search");
    assert!(!suggests(&window));
}

#[test]
fn the_preview_of_a_link_can_be_left_out() {
    let mut window = typing("see https://example.org/docs");
    assert!(window.place("https://example.org/docs").is_some());
    let label = window.state.session.composer_vm().link_preview.unwrap();
    for name in [label.disable_label, label.above_label, label.small_label] {
        window.clicks(name);
    }
    let chosen = window.state.session.composer_vm().link_preview.unwrap();
    assert!(chosen.is_disabled && chosen.show_above_text && chosen.prefer_small_media);
}
