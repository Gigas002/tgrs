//! A QR code on a white plate, for every screen that shows one.

use std::sync::Arc;

use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::{layout::Length, properties::Padding},
    style::Style,
    view::{ObjectFit, sized_box, svg, zstack},
};

use crate::{
    icons::{QrTree, svg_icon},
    tokens::Theme,
};

/// The plate of a code, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Plate {
    /// Width and height of the code's picture.
    pub picture: f64,
    /// From the picture to the plate's edge.
    pub padding: f64,
    /// The plate's corners.
    pub radius: f64,
}

/// `code`, a picture called `name`, on its plate with the `mark` over its middle; an empty
/// plate until it is there. It stays white in every theme, as scanners expect it.
pub fn qr_code<State: 'static>(
    code: Option<Arc<QrTree>>,
    name: &str,
    plate: Plate,
    mark: Option<Box<AnyWidgetView<State>>>,
) -> impl WidgetView<State> + use<State> {
    let code = code.map(|code| {
        svg(code)
            .decorative(false)
            .with_alt_text(name)
            .fit(ObjectFit::Contain)
    });
    let side = Length::px(plate.picture);
    let whole = Length::px(plate.picture + 2.0 * plate.padding);
    sized_box(zstack((code, mark)).dims((side, side)))
        .padding(Padding::all(Length::px(plate.padding)))
        .dims((whole, whole))
        .background_color(Color::WHITE)
        .corner_radius(Length::px(plate.radius))
}

/// The SVG `icon` in the middle of a disc `size` wide, to put over a code.
pub fn disc<State: 'static>(
    icon: &'static str,
    size: f64,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    /// How much of the disc the icon has.
    const ICON: f64 = 0.68;

    zstack((svg_icon(icon, theme.palette.accent_fg, size * ICON),))
        .dims((Length::px(size), Length::px(size)))
        .background_color(theme.palette.qr_mark)
        .corner_radius(Length::px(size / 2.0))
}
