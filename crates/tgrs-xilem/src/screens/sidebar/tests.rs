use crate::test_support::Window;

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
