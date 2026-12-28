use super::*;

#[test]
fn each_control_has_the_style_of_its_name() {
    Control::install(|name| Style {
        radius: Some(px(name.len() as f32)),
        ..Style::default()
    });
    assert_eq!(Control::Button.style().radius, Some(px(6.0)));
    assert_eq!(Control::bubble(true).style().radius, Some(px(10.0)));
    assert_eq!(Control::bubble(false).style().radius, Some(px(9.0)));
    assert_eq!(Control::Menu.style().radius, Some(px(4.0)));
}

#[test]
fn a_border_needs_its_color_or_its_width() {
    P::install(|_| 0x8080_80ff);
    let style = Style::default();
    assert_eq!(style.line(), None);
    let border = Some(gpui::rgba(0xff00_00ff));
    let red = Style { border, ..style };
    assert_eq!(red.line(), Some((px(1.0), gpui::rgba(0xff00_00ff))));
    let border_width = Some(px(3.0));
    let thick = Style {
        border_width,
        ..style
    };
    assert_eq!(thick.line(), Some((px(3.0), P::popover_border())));
}
