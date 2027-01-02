//! Reactions to choose from, on their own over a menu.

use rune::{Anim, Curve, Easing, El, el, row};

use crate::{
    atoms::{button::pressable, label::text},
    icons::icon,
    tokens::{NightPalette as P, Size},
};

/// How large an emoji's letter is that fills a space 1 wide.
pub(super) const EMOJI: f32 = 0.84;
/// How much larger one is under the pointer.
const HOVERED: f32 = 1.24;
/// How long it takes to become that, in seconds.
const HOVERING: f32 = 0.2;
/// How far the strip stands out at the left of the narrowest menu.
const LEFT: f32 = 21.0;
/// The circle behind the arrow, and the arrow.
const MORE: [f32; 2] = [22.0, 24.0];
/// The circles between the strip and the menu: their radius, how far their middle is from the
/// right of the strip, and how far under it that is.
const CIRCLES: [[f32; 3]; 2] = [[7.0, 32.0, 0.0], [3.5, 27.5, 12.0]];

/// How far a menu with a strip is from the corner of both.
pub fn menu_corner() -> [f32; 2] {
    [LEFT, Size::reactions_height() + Size::reactions_gap()]
}

/// What is `shown` in a space of that size, for a reaction.
pub(super) fn tile([width, height]: [f32; 2], says: &str, shown: El) -> El {
    let curve: Anim = Curve::tween(HOVERING, Easing::cubic(0.37, 0.0, 0.63, 1.0)).into();
    pressable(el().size(width, height).center())
        .label(says)
        .child(shown)
        .hover_scale(HOVERED)
        .hover_motion(curve, curve)
}

/// An emoji to react with.
pub fn emoji_tile(emoji: &str) -> El {
    let letter = Size::reactions_image() * EMOJI;
    let shown = text(emoji, letter, P::text_primary());
    tile([Size::reactions_tile(); 2], emoji, shown)
}

/// The arrow for more of them, which is the SVG at `path`; it `says` that.
pub fn more_tile(path: &'static str, says: &str) -> El {
    let [circle, arrow] = MORE;
    let arrow = icon(path, arrow, P::reactions_more());
    let circle = el().size(circle, circle).center().radius(circle / 2.0);
    let shown = circle.fill(P::reactions_more_bg()).child(arrow);
    tile([Size::reactions_tile(); 2], says, shown)
}

/// `menu` with a strip of these `tiles` over it, at its right.
pub fn over_menu(menu: El, tiles: Vec<El>) -> El {
    let height = Size::reactions_height();
    let width = Size::reactions_tile() * tiles.len() as f32 + 2.0 * Size::reactions_padding();
    let circles = CIRCLES.map(|[radius, right, under]| {
        let circle = el().size(2.0 * radius, 2.0 * radius).radius(radius);
        let (top, right) = (height + under - radius, right - radius);
        let circle = circle.fill(P::reactions_bg());
        circle.pin(None, Some(top), Some(right), None)
    });
    let strip = row()
        .size(width, height)
        .px(Size::reactions_padding())
        .items_center()
        .radius(height / 2.0)
        .fill(P::reactions_bg())
        .shadow(1.0, 6.0, P::bg().alpha(0.5))
        .key("reactions")
        .children(tiles);
    let [left, top] = menu_corner();
    let right = Size::reactions_right();
    el().key("menu and reactions")
        .pl(left)
        .pt(top)
        .pr(right)
        .child(menu.min_w((width - left - right).max(Size::menu_min_width())))
        .children(circles)
        .child(strip.pin(None, Some(0.0), Some(0.0), None))
}
