use super::*;

const ICON: &str = r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24"><path fill="currentColor" d="M0 0h24v24z"/></svg>"#;

#[test]
fn an_icon_is_read_once_per_color() {
    install_icons([("icons/a.svg", ICON)]);
    let white = colored("icons/a.svg", Color::WHITE);
    assert_eq!(white.size(), Size::new(24.0, 24.0));
    assert!(Arc::ptr_eq(&white, &colored("icons/a.svg", Color::WHITE)));
    assert!(!Arc::ptr_eq(&white, &colored("icons/a.svg", Color::BLACK)));
}

/// Regression: it was seen as a whole, and where nothing was to be seen it was black.
#[test]
fn an_icon_is_as_translucent_as_its_color() {
    install_icons([("icons/a.svg", ICON)]);
    for (part, opacity) in [(51, "0.2"), (0, "0")] {
        let color = Color::from_rgba8(255, 0, 0, part);
        let fill = format!("#ff0000\" fill-opacity=\"{opacity}");
        let same = Drawing::parse(&ICON.replace("currentColor", &fill)).unwrap();
        assert_eq!(*colored("icons/a.svg", color), same);
    }
}

#[test]
fn an_icon_can_be_another_later_but_never_a_broken_one() {
    install_icons([("icons/a.svg", ICON)]);
    assert_eq!(colored("icons/a.svg", Color::WHITE).size().width, 24.0);
    install_icons([("icons/a.svg", ICON.replace("0 0 24 24", "0 0 32 32"))]);
    assert_eq!(colored("icons/a.svg", Color::WHITE).size().width, 32.0);
    install_icons([("icons/a.svg", "<svg"), ("icons/b.svg", "<svg")]);
    assert_eq!(colored("icons/a.svg", Color::WHITE).size().width, 32.0);
    assert_eq!(*colored("icons/b.svg", Color::WHITE), Drawing::default());
}
