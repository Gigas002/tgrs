use super::*;

#[test]
fn each_control_has_the_style_of_its_name() {
    let controls = Controls::new(|name| Style {
        radius: Some(name.len() as f64),
        ..Style::default()
    });
    assert_eq!(controls.get(Control::Button).radius, Some(6.0));
    assert_eq!(controls.bubble(true).radius, Some(10.0));
    assert_eq!(controls.bubble(false).radius, Some(9.0));
    assert_eq!(controls.get(Control::Menu).radius, Some(4.0));
}

#[test]
fn a_border_needs_its_color_or_its_width() {
    let palette = Palette::new(|_| 0x8080_80ff, &[1]);
    let red = Color::from_rgba8(0xff, 0, 0, 0xff);
    let style = Style::default();
    assert_eq!(style.line(&palette).0, 0.0);
    let border = Some(red);
    assert_eq!(Style { border, ..style }.line(&palette), (1.0, red));
    let border_width = Some(3.0);
    let thick = Style {
        border_width,
        ..style
    };
    assert_eq!(thick.line(&palette), (3.0, palette.popover_border));
}
