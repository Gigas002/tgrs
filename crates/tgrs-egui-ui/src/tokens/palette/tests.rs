use super::*;

#[test]
fn the_colors_can_be_replaced() {
    for color in [0x0102_03ff, 0x0405_06ff] {
        NightPalette::install(|_| color);
        assert_eq!(NightPalette::bg(), rgba(color));
        assert_eq!(NightPalette::peer(-1), rgba(color));
    }
}
