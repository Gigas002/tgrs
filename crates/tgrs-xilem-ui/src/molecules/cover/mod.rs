//! The colored top of the page a program starts with.

use std::{fmt::Write as _, sync::Arc};

use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::{
        kurbo::Size,
        layout::{Dim, Length, UnitPoint},
    },
    style::Style,
    view::{ZStackExt, zstack},
};

use crate::{
    icons::{Drawing, drawing, svg_of},
    tokens::{Theme, properties::down},
};

#[cfg(test)]
mod tests;

/// Height of the cover.
pub const HEIGHT: f64 = 208.0;
/// Where the middle of the picture on it is.
const PICTURE: f64 = 100.0;
/// Windows that are narrower than this have less of the clouds.
const ENOUGH: f64 = 880.0;
/// Width of a side with all of its cloud.
const SIDE: f64 = 260.0;

/// A circle of a cloud: how far its middle is from the window's side and from the cover's
/// top, and its radius.
type Puff = [f64; 3];
/// The cloud at the left, and the one at the right.
const CLOUDS: [&[Puff]; 2] = [
    &[
        [4.0, 196.0, 84.0],
        [88.0, 206.0, 50.0],
        [146.0, 214.0, 34.0],
        [186.0, 218.0, 20.0],
    ],
    &[
        [-6.0, 172.0, 66.0],
        [64.0, 188.0, 60.0],
        [134.0, 204.0, 48.0],
        [190.0, 218.0, 30.0],
        [226.0, 220.0, 16.0],
    ],
];
/// Where an icon over a cloud is: its middle as for a [`Puff`], and how it is turned.
const PLACES: [&[[f64; 3]]; 2] = [
    &[
        [30.0, 78.0, -0.2],
        [84.0, 116.0, 0.18],
        [140.0, 142.0, -0.14],
        [190.0, 172.0, 0.24],
    ],
    &[
        [34.0, 72.0, 0.16],
        [88.0, 98.0, -0.2],
        [146.0, 126.0, 0.14],
        [206.0, 160.0, -0.22],
    ],
];
/// Width of an icon over a cloud.
const ICON: f64 = 34.0;

/// The cloud and the icons at the paths `icons` at the left or right (`mirrored`) side of the
/// cover in `color`, as an SVG `width` wide. What is further from the window's side stays.
fn art(mirrored: bool, icons: [&str; 4], color: Color, width: f64) -> String {
    let rgba = color.to_rgba8();
    let hex = format!("#{:02x}{:02x}{:02x}", rgba.r, rgba.g, rgba.b);
    let opacity = f32::from(rgba.a) / 255.0;
    let side = usize::from(mirrored);
    let at = |x: f64| if mirrored { SIDE - x } else { x };
    let from = if mirrored { 0.0 } else { SIDE - width };
    let mut svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="{from} 0 {width} {HEIGHT}"><g fill-opacity="{opacity}" stroke-opacity="{opacity}">"#
    );
    for [x, y, r] in CLOUDS[side] {
        let x = at(*x);
        let _ = write!(svg, r#"<circle cx="{x}" cy="{y}" r="{r}" fill="{hex}"/>"#);
    }
    for ([x, y, turn], icon) in PLACES[side].iter().zip(icons) {
        let (x, degrees) = (at(*x), turn.to_degrees());
        let (left, top) = (x - ICON / 2.0, y - ICON / 2.0);
        let placed = format!(r#"<svg x="{left}" y="{top}" width="{ICON}" height="{ICON}" "#);
        let icon = svg_of(icon).replacen("<svg ", &placed, 1);
        let icon = icon.replace("currentColor", &hex);
        let _ = write!(
            svg,
            r#"<g transform="rotate({degrees} {x} {y})">{icon}</g>"#
        );
    }
    svg.push_str("</g></svg>");
    svg
}

/// A cover for a window `width` wide with `picture` in its middle, and the icons at the paths
/// `icons` over the clouds at its left and right.
pub fn cover<State: 'static>(
    width: f64,
    picture: Box<AnyWidgetView<State>>,
    icons: [[&str; 4]; 2],
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    // The last circles stay
    let hidden = ((ENOUGH - width) / 4.0).clamp(0.0, 90.0);
    let size = Size::new(SIDE - hidden, HEIGHT);
    let color = theme.palette.sign_in_cover_art;
    let side = |mirrored: bool| {
        let svg = art(mirrored, icons[usize::from(mirrored)], color, size.width);
        drawing(
            Arc::new(Drawing::parse(&svg).unwrap_or_default()),
            None,
            size,
        )
    };
    let colors = [
        (0.0, theme.palette.sign_in_cover_top),
        (1.0, theme.palette.sign_in_cover_bottom),
    ];
    let picture = zstack((picture,)).dims((Dim::Stretch, Length::px(PICTURE * 2.0)));
    zstack((
        side(false).alignment(UnitPoint::TOP_LEFT),
        side(true).alignment(UnitPoint::TOP_RIGHT),
        picture.alignment(UnitPoint::TOP),
    ))
    .dims((Dim::Stretch, Length::px(HEIGHT)))
    .background_gradient(down(&colors))
}
