use gpui::rgba;

use super::*;

#[test]
fn a_chip_has_the_look_of_all_chips() {
    // Another color for each
    P::install(|name| name.len() as u32 * 256 + 255);
    let style = Style {
        foreground: Some(rgba(0x111111ff)),
        background: Some(rgba(0x222222ff)),
        hover: Some(rgba(0x333333ff)),
        ..Style::default()
    };
    let own = [0x111111ff, 0x222222ff, 0x333333ff].map(rgba);
    assert_eq!(chip_colors(false, &style), own);
    // One that is chosen has no colors of the theme for others
    let usual = chip_colors(true, &style.shape());
    let accent = [P::text_primary(), P::accent(), P::surface_selected_hover()];
    assert_eq!(usual, accent);
    assert_ne!(usual, chip_colors(false, &Style::default()));
}
