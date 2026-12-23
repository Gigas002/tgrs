use super::*;

const ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M0 0h24v24z"/></svg>"#;

#[test]
fn an_icon_is_parsed_once_per_color() {
    let white = icon_tree(ICON, Color::WHITE);
    assert_eq!(white.size().width(), 24.0);
    assert!(Arc::ptr_eq(&white, &icon_tree(ICON, Color::WHITE)));
    assert!(!Arc::ptr_eq(&white, &icon_tree(ICON, Color::BLACK)));
}

#[test]
fn a_broken_icon_draws_nothing() {
    assert_eq!(icon_tree("<svg", Color::WHITE).size().width(), 1.0);
}
