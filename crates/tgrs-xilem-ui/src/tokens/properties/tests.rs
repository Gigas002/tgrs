use super::*;
use crate::test_support::theme;

#[test]
fn a_style_replaces_the_look_of_a_button() {
    let [red, blue] = [
        Color::from_rgba8(255, 0, 0, 255),
        Color::from_rgba8(0, 0, 255, 255),
    ];
    let own = Look::new([1.0, 2.0], 3.0).filled([red; 3]);
    let themed = own.themed(Style {
        hover: Some(blue),
        radius: Some(9.0),
        ..Style::default()
    });
    assert_eq!(themed.fills, [red, blue, blue]);
    assert_eq!((themed.padding, themed.radius), ([1.0, 2.0], 9.0));
    assert_eq!(themed.rest(blue).fills, [blue; 3]);
}

#[test]
fn the_caret_has_a_color_of_its_own_if_the_theme_says_so() {
    let mut palette = theme().palette;
    palette.caret = Color::TRANSPARENT;
    palette.accent_text = Color::from_rgba8(0, 0, 255, 255);
    assert_eq!(caret(&palette).color, palette.accent_text);
    palette.caret = Color::WHITE;
    assert_eq!(caret(&palette).color, Color::WHITE);
}
