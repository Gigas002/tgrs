use super::*;
use crate::tokens::install_for_tests;

#[test]
fn each_control_has_the_style_of_its_name() {
    Control::install(|name| Style {
        radius: Some(name.len() as f32),
        hover: Some(Color::WHITE),
        ..Style::default()
    });
    assert_eq!(Control::Button.style().radius, Some(6.0));
    assert_eq!(Control::bubble(true).style().radius, Some(10.0));
    assert_eq!(Control::bubble(false).style().radius, Some(9.0));
    assert_eq!(Control::Menu.style().radius, Some(4.0));
    let telling = Control::Chip.style_unless(true);
    assert_eq!((telling.radius, telling.hover), (Some(4.0), None));
}

#[test]
fn a_border_needs_its_color_or_its_width() {
    install_for_tests();
    let style = Style::default();
    assert_eq!(style.line(), None);
    let border = Some(Color::WHITE);
    let white = Style { border, ..style };
    assert_eq!(white.line(), Some((1.0, Color::WHITE)));
    let border_width = Some(3.0);
    let thick = Style {
        border_width,
        ..style
    };
    assert_eq!(thick.line(), Some((3.0, P::popover_border())));
}
