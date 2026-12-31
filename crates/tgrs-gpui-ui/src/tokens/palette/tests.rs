use super::*;
use crate::tokens::{Control, Style};

/// Another color for each token.
fn color(name: &str) -> u32 {
    let mix = |hash: u32, letter: u8| (hash ^ u32::from(letter)).wrapping_mul(0x0100_0193);
    name.bytes().fold(0x811c_9dc5, mix)
}

#[test]
fn what_is_in_a_selected_message_has_other_colors() {
    NightPalette::install(color);
    NightPalette::install_peers(color, &[1]);
    let own = Some(rgba(0x1234_56ff));
    Control::install(|_| Style {
        background: own,
        ..Style::default()
    });
    let seen = || {
        [
            NightPalette::bubble_in(),
            NightPalette::meta_out(),
            NightPalette::file_in_wave(),
            NightPalette::peer(7),
            NightPalette::bg(),
        ]
    };
    let usual = seen();
    assert_eq!(usual[0], rgba(color("message.inBg")));
    let selected = NightPalette::in_message(true, seen);
    let of = |token| rgba(color(token));
    let expected = [
        of("selected.inBg"),
        of("selected.date"),
        of("selected.wave"),
        of("selected.from"),
        usual[4],
    ];
    assert_eq!(selected, expected);
    assert_eq!(NightPalette::in_message(false, seen), usual);
    assert_eq!(seen(), usual, "only what is in the message");
    // A color of the theme for all bubbles would hide that one is selected
    let bubble = || Control::bubble(true).style().background;
    assert_eq!(
        (bubble(), NightPalette::in_message(true, bubble)),
        (own, None)
    );
    let chip = || Control::Chip.style().background;
    assert_eq!(NightPalette::in_message(true, chip), own);
}
