use super::*;

#[test]
fn every_icon_is_drawn_in_the_current_color() {
    for icon in Icon::ALL {
        let svg = icon.svg();
        assert!(
            svg.starts_with("<svg") && svg.contains("currentColor"),
            "{icon:?}"
        );
        assert_eq!(Icon::at(icon.path()), Some(*icon));
    }
}

#[test]
fn icons_and_glyphs_name_each_other() {
    let mut names: Vec<_> = Icon::ALL.iter().map(|icon| icon.name()).collect();
    let mut glyphs: Vec<_> = GLYPHS.keys().copied().collect();
    names.sort_unstable();
    glyphs.sort_unstable();
    assert_eq!(names, glyphs);
}
