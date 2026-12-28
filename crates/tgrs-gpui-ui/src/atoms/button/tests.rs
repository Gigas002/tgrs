use gpui::rgba;

use super::*;

fn plain() -> Look {
    Look {
        fg: rgba(1),
        fill: rgba(2),
        hovered: rgba(3),
        padding: [px(1.0), px(2.0)],
        radius: px(3.0),
        style: Style::default(),
    }
}

#[test]
fn a_look_keeps_what_the_theme_leaves_out() {
    assert_eq!(plain().themed(Style::default()), plain());
    let style = Style {
        radius: Some(px(9.0)),
        hover: Some(rgba(7)),
        ..Style::default()
    };
    let look = plain().themed(style);
    assert_eq!((look.radius, look.hovered), (px(9.0), rgba(7)));
    assert_eq!((look.fg, look.fill), (rgba(1), rgba(2)));
}

#[test]
fn a_button_whose_color_says_something_keeps_it() {
    let style = Style {
        background: Some(rgba(9)),
        radius: Some(px(9.0)),
        ..Style::default()
    };
    let look = plain().themed(unless(true, style));
    assert_eq!((look.fill, look.radius), (rgba(2), px(9.0)));
    assert_eq!(plain().themed(unless(false, style)).fill, rgba(9));
}
