use xilem::masonry::kurbo::Point;

use crate::test_support::Window;

/// The left edge of what says `text`.
fn left(window: &Window, text: &str) -> f64 {
    window.place(text).unwrap().x0
}

#[test]
fn a_dragged_splitter_sizes_its_panel() {
    // Over the edge of the chats, and with a place of its own
    for look in ["[sizes]\n\"splitter.width\" = 0", ""] {
        let mut window = Window::with_chats();
        window.theme_is(look);
        window.clicks("Alice");
        let chat = left(&window, "Write a message");
        let width = |window: &Window| {
            let panels = &window.state.settings.theme.panels;
            f64::from(
                window
                    .state
                    .session
                    .panel_width(panels, super::Panel::Chats),
            )
        };
        let folders = if look.is_empty() { 72.0 } else { 68.0 };
        let edge = Point::new(folders + width(&window), 600.0);
        let edge = if look.is_empty() {
            edge + (2.0, 0.0)
        } else {
            edge - (2.0, 0.0)
        };
        let was = width(&window);
        window.drags(edge, edge + (70.0, 5.0));
        assert_eq!(width(&window), was + 70.0, "{look:?}");
        assert_eq!(left(&window, "Write a message"), chat + 70.0, "{look:?}");
    }
}

#[test]
fn the_archive_is_a_row_where_the_theme_says_so() {
    let mut window = Window::with_chats();
    assert!(window.place("Archived chats").is_none());
    window.theme_is("[chat_list]\narchive = \"row\"");
    window.clicks("Archived chats");
    assert!(window.place("Old Releases").is_some());
    assert!(window.place("UI Design Notes").is_none());
}

#[test]
fn a_photo_is_asked_for_once() {
    let mut window = Window::with_chats();
    let path = std::path::Path::new("/nonexistent/photo.jpg");
    assert!(window.state.photo(path).is_none());
    assert!(window.state.photo(path).is_none());
    assert_eq!(window.photos_asked_for(), [path]);
}
