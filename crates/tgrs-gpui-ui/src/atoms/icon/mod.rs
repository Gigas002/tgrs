//! Monochrome SVG icon atom backed by [`crate::icons::Icons`].

use gpui::{Rgba, Svg, prelude::*, px, svg};

/// Renders an embedded monochrome SVG icon tinted with `color`.
pub fn svg_icon(path: &'static str, size_px: f32, color: Rgba) -> Svg {
    svg()
        .path(path)
        .size(px(size_px))
        .text_color(color)
        .flex_shrink_0()
}
