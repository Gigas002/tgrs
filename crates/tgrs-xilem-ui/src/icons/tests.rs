use super::*;

const ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M0 0h24v24z"/></svg>"#;

#[test]
fn an_icon_is_read_once_per_color() {
    let white = colored(ICON, Color::WHITE);
    assert_eq!(white.size(), Size::new(24.0, 24.0));
    assert!(Arc::ptr_eq(&white, &colored(ICON, Color::WHITE)));
    assert!(!Arc::ptr_eq(&white, &colored(ICON, Color::BLACK)));
}

#[test]
fn a_broken_icon_draws_nothing() {
    assert_eq!(*colored("<svg", Color::WHITE), Drawing::default());
}
