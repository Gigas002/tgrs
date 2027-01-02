use super::*;

#[test]
fn other_fonts_are_used_only_if_the_theme_says_so() {
    let mut theme = Theme::default();
    let any_other = |theme: &Theme| Families::new(theme, &Families::default()).any_other;
    assert!(
        any_other(&theme),
        "nobody has to name a font for each script"
    );
    theme.fonts.fallback.retain(|name| name != "system");
    assert!(!any_other(&theme));
}

#[test]
fn every_icon_can_be_drawn() {
    for icon in Icon::ALL {
        let drawn = rune::OwnedIcon::from_restricted_svg(icon.path(), icon.svg());
        assert!(drawn.is_ok(), "{icon:?}: {drawn:?}");
    }
}
