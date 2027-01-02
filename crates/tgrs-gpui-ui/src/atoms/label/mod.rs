//! Text.

use gpui::{
    App, AvailableSpace, Div, Pixels, Rgba, SharedString, Window, div, prelude::*, px, size,
};

use crate::tokens::{Face, Lettered, NightPalette as P, Typeface};

/// `words` in one line.
pub fn text(words: impl Into<SharedString>, face: impl Into<Face>, color: Rgba) -> Div {
    div()
        .flex_shrink_0()
        .whitespace_nowrap()
        .face(face.into())
        .text_color(color)
        .child(words.into())
}

/// `words` in one line, cut where there is no more space.
pub fn line(words: impl Into<SharedString>, face: impl Into<Face>, color: Rgba) -> Div {
    div()
        .min_w_0()
        .truncate()
        .face(face.into())
        .text_color(color)
        .child(words.into())
}

/// A panel's `title`, and under it the `subtitle` in `color` unless it is empty.
pub fn titles(
    title: impl Into<SharedString>,
    subtitle: impl Into<SharedString>,
    color: Rgba,
) -> Div {
    let title = line(title, Typeface::panel_title(), P::text_primary());
    let subtitle = Some(subtitle.into()).filter(|subtitle| !subtitle.is_empty());
    let subtitle = subtitle.map(|words| line(words, Typeface::panel_subtitle(), color));
    div()
        .flex_1()
        .min_w_0()
        .flex()
        .flex_col()
        .gap(px(1.0))
        .child(title)
        .children(subtitle)
}

/// How wide `element` is where it is given as much room as it wants. Only while a window lays
/// out what is in it.
pub fn width_of(element: impl IntoElement, window: &mut Window, cx: &mut App) -> Pixels {
    let room = size(AvailableSpace::MaxContent, AvailableSpace::MaxContent);
    let mut element = element.into_any_element();
    element.layout_as_root(room, window, cx).width
}
