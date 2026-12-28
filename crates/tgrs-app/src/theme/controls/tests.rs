use super::*;
use crate::theme::tests;

fn read(toml: &str) -> (Controls, Vec<String>) {
    let (theme, warnings) = tests::read(toml);
    (theme.controls, warnings)
}

#[test]
fn a_control_has_only_what_the_theme_sets() {
    let (controls, warnings) = read(
        "[palette]\nred = '#ff0000'\n[colors]\n'surface.hover' = '#00ff00'\n\
         [controls.button]\nradius = 4\npadding = [12, 6]\nbackground = 'red'\n\
         hover = 'surface.hover'\n[controls.menu]\npadding = 3\nborder_width = 1.5",
    );
    assert_eq!(warnings, [""; 0]);
    let button = Style {
        radius: Some(4.0),
        padding: Some([12.0, 6.0]),
        background: Some(0xff00_00ff),
        hover: Some(0x00ff_00ff),
        ..Style::default()
    };
    assert_eq!(controls.get(Control::Button), button);
    assert_eq!(controls.get(Control::Menu).padding, Some([3.0, 3.0]));
    assert_eq!(controls.get(Control::Menu).border_width, Some(1.5));
    assert_eq!(controls.get(Control::Tab), Style::default());
}

#[test]
fn a_wrong_style_is_skipped() {
    let (controls, warnings) = read(
        "[controls]\nknob = 1\n[controls.chip]\nradius = -1\npadding = [1, 2, 3]\n\
         background = 'no.such'\nshadow = 3",
    );
    assert_eq!(controls, Controls::default());
    assert_eq!(warnings.len(), 5, "{warnings:?}");
}
