//! A notice that floats over the window for a while.

use xilem::{
    WidgetView,
    masonry::{layout::Length, properties::BoxShadow},
    style::Style,
    view::sized_box,
};

use crate::{
    atoms::label::lettered,
    bubble::{Shape, bubble},
    tokens::{Face, Theme, sides},
};

/// The widest it gets.
const WIDTH: f64 = 480.0;

/// `words` over whatever is behind them; `failed` if they tell what went wrong.
pub fn notice<State: 'static>(
    words: String,
    failed: bool,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let (palette, sizes) = (theme.palette, theme.spacing);
    let (fill, color) = if failed {
        (palette.toast_error, palette.toast_error_text)
    } else {
        (palette.toast, palette.toast_text)
    };
    let shape = Shape {
        max_width: WIDTH,
        corners: [sizes.toast_radius; 4],
        background: fill,
        border: (1.0, palette.toast_border),
        tip: None,
    };
    let size = theme.typography.small;
    let words = lettered(words, Face::new(None, size, false).in_lines(size * 1.25)).color(color);
    // The line is over it
    let words = sized_box(words).padding(sides([sizes.toast_x, sizes.toast_y]));
    let shadow = BoxShadow::new(palette.toast_shadow, (0.0, 2.0)).blur(Length::px(12.0));
    sized_box(bubble(shape, words))
        .corner_radius(Length::px(sizes.toast_radius))
        .box_shadow(shadow)
}
