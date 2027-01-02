//! The colored top of the page a program starts with.

use gpui::{
    AnyElement, Div, Pixels, Transformation, div, linear_color_stop, linear_gradient, prelude::*,
    px, radians,
};

use crate::{atoms::button::icon, tokens::NightPalette as P};

/// Height of the cover.
pub const HEIGHT: f32 = 208.0;
/// Where the middle of the picture on it is.
const PICTURE: f32 = 100.0;
/// Windows that are narrower than this have less of the clouds.
const ENOUGH: f32 = 880.0;

/// A circle of a cloud: how far its middle is from the window's side and from the cover's
/// top, and its radius.
type Puff = [f32; 3];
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
const PLACES: [&[[f32; 3]]; 2] = [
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
const ICON: f32 = 34.0;

/// A cover for a window `width` wide with `picture` in its middle, and the SVGs at the paths
/// `icons` over the clouds at its left and right.
pub fn cover(width: Pixels, picture: AnyElement, icons: [[&'static str; 4]; 2]) -> Div {
    // The last circles stay
    let hidden = ((ENOUGH - f32::from(width)) / 4.0).clamp(0.0, 90.0);
    let art = P::sign_in_cover_art();
    let down = linear_gradient(
        180.0,
        linear_color_stop(P::sign_in_cover_top(), 0.0),
        linear_color_stop(P::sign_in_cover_bottom(), 1.0),
    );
    let mut cover = div()
        .relative()
        .w_full()
        .h(px(HEIGHT))
        .flex_shrink_0()
        .overflow_hidden()
        .bg(down);
    for (side, ((cloud, places), icons)) in CLOUDS.iter().zip(PLACES).zip(icons).enumerate() {
        // `x` from the side, for something `size` wide
        let at = |x: f32, y: f32, size: f32| {
            let (x, y) = (px(x - hidden - size / 2.0), px(y - size / 2.0));
            let part = div().absolute().size(px(size)).top(y);
            if side == 0 {
                part.left(x)
            } else {
                part.right(x)
            }
        };
        let puff = |[x, y, r]: &Puff| at(*x, *y, r * 2.0).rounded_full().bg(art);
        cover = cover.children(cloud.iter().map(puff));
        let icon = |([x, y, turn], path): (&[f32; 3], &'static str)| {
            let turned = Transformation::rotate(radians(*turn));
            at(*x, *y, ICON).child(icon(path, ICON, art).with_transformation(turned))
        };
        cover = cover.children(places.iter().zip(icons).map(icon));
    }
    let middle = div()
        .absolute()
        .top_0()
        .left_0()
        .right_0()
        .h(px(PICTURE * 2.0))
        .flex()
        .items_center()
        .justify_center();
    cover.child(middle.child(picture))
}
