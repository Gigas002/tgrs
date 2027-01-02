//! Reactions to choose from, on their own over a menu.

use gpui::{
    BoxShadow, Div, ElementId, Pixels, Point, Role, SharedString, Stateful, div, point, prelude::*,
    px,
};

use crate::{
    atoms::{button::icon, label::text},
    tokens::{NightPalette as P, Size, faded},
};

/// How large an emoji's letter is that fills a space 1 wide.
const EMOJI: f32 = 0.84;
/// How much larger one is under the pointer.
const HOVERED: f32 = 1.24;
/// How far the strip stands out at the left of the narrowest menu.
const LEFT: Pixels = px(21.0);
/// The circle behind the arrow, and the arrow.
const MORE: [Pixels; 2] = [px(22.0), px(24.0)];
/// The circles between the strip and the menu: their radius, how far their middle is from the
/// right of the strip, and how far under it that is.
const CIRCLES: [[Pixels; 3]; 2] = [[px(7.0), px(32.0), px(0.0)], [px(3.5), px(27.5), px(12.0)]];
/// A tile, for what is on it.
const GROUP: &str = "reaction-tile";

/// How far a menu with a strip is from the corner of both.
pub fn menu_corner() -> Point<Pixels> {
    point(LEFT, Size::reactions_height() + Size::reactions_gap())
}

/// A space of that size for a reaction.
fn tile(
    id: impl Into<ElementId>,
    space: gpui::Size<Pixels>,
    says: impl Into<SharedString>,
) -> Stateful<Div> {
    div()
        .id(id)
        .group(GROUP)
        .role(Role::Button)
        .aria_label(says)
        .w(space.width)
        .h(space.height)
        .flex_shrink_0()
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
}

/// An emoji to react with, which is `image` large in such a space.
pub(super) fn emoji_in(
    id: impl Into<ElementId>,
    space: gpui::Size<Pixels>,
    image: Pixels,
    emoji: &'static str,
) -> Stateful<Div> {
    let letter = image * EMOJI;
    let shown = text(emoji, letter, P::text_primary());
    let shown = shown.group_hover(GROUP, |shown| shown.text_size(letter * HOVERED));
    tile(id, space, emoji).child(shown)
}

/// An emoji to react with.
pub fn emoji_tile(id: impl Into<ElementId>, emoji: &'static str) -> Stateful<Div> {
    emoji_in(id, each(), Size::reactions_image(), emoji)
}

/// The space for each of them over a menu.
fn each() -> gpui::Size<Pixels> {
    gpui::Size::new(Size::reactions_tile(), Size::reactions_tile())
}

/// The arrow for more of them, which is the SVG at `path`; it `says` that.
pub fn more_tile(
    id: impl Into<ElementId>,
    path: &'static str,
    says: impl Into<SharedString>,
) -> Stateful<Div> {
    let [circle, arrow] = MORE;
    let larger = circle * HOVERED;
    let circle = div()
        .size(circle)
        .rounded_full()
        .bg(P::reactions_more_bg())
        .flex()
        .items_center()
        .justify_center()
        .group_hover(GROUP, |shown| shown.size(larger));
    tile(id, each(), says).child(circle.child(icon(path, arrow.into(), P::reactions_more())))
}

/// What is under reactions that are over something else.
pub(super) fn shadow() -> BoxShadow {
    BoxShadow {
        color: faded(P::bg(), 0.5).into(),
        offset: point(px(0.0), px(1.0)),
        blur_radius: px(6.0),
        spread_radius: px(0.0),
        inset: false,
    }
}

/// `menu` with a strip of these `tiles` over it, at its right.
pub fn over_menu(menu: Stateful<Div>, tiles: Vec<Stateful<Div>>) -> Stateful<Div> {
    let height = Size::reactions_height();
    let right = Size::reactions_right();
    let width = Size::reactions_tile() * tiles.len() as f32 + Size::reactions_padding() * 2.0;
    let circles = CIRCLES.map(|[radius, right, under]| {
        div()
            .absolute()
            .top(height + under - radius)
            .right(right - radius)
            .size(radius * 2.0)
            .rounded_full()
            .bg(P::reactions_bg())
    });
    let strip = div()
        .id("reactions")
        .absolute()
        .top_0()
        .right_0()
        .w(width)
        .h(height)
        .rounded_full()
        .bg(P::reactions_bg())
        .shadow(vec![shadow()])
        .occlude()
        .flex()
        .items_center()
        .justify_center()
        .children(tiles);
    let corner = menu_corner();
    div()
        .id("menu-and-reactions")
        .relative()
        .pl(corner.x)
        .pt(corner.y)
        .pr(right)
        .child(menu.min_w((width - corner.x - right).max(Size::menu_min_width())))
        .child(strip)
        .children(circles)
}
