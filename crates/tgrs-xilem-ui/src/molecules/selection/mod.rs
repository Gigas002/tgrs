//! What there is while messages are selected: a mark beside each, and the buttons for them.

use xilem::{
    Color, WidgetView,
    masonry::{
        layout::{Length, UnitPoint},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{flex_row, sized_box, zstack},
};

use crate::{
    atoms::{
        line::line,
        pressable::{Fill, pressable},
    },
    icons::svg_icon,
    tokens::{Face, Theme, sides},
};

/// The mark at the right of a message, whose bubble ends `above` the bottom of what this is put
/// in the corner of: with the SVG `picked` in it if it is selected.
pub fn check<State: 'static>(
    picked: Option<&'static str>,
    above: f64,
    theme: &Theme,
) -> impl WidgetView<State> + use<State> {
    let (palette, sizes) = (&theme.palette, &theme.spacing);
    let (size, line) = (sizes.check_size, sizes.check_line_width);
    // The line is on the edge of the circle
    let (whole, out) = (size + line, line / 2.0);
    let behind = match picked {
        Some(_) => palette.check_on,
        None => palette.check_bg,
    };
    let mark = picked.map(|path| svg_icon(path, palette.check_mark, size));
    let circle = zstack((mark,))
        .alignment(UnitPoint::CENTER)
        .background_color(behind)
        .border(palette.check_line, Length::px(line))
        .corner_radius(Length::px(whole / 2.0))
        .dims((Length::px(whole), Length::px(whole)));
    sized_box(circle).padding(Padding {
        right: Length::px(sizes.check_right - out),
        bottom: Length::px(sizes.check_bottom - out + above),
        ..Padding::ZERO
    })
}

/// The font of the buttons.
fn face(theme: &Theme) -> Face {
    let size = theme.spacing.selection_text as f32;
    theme.text(size).bold()
}

/// A button for the selected messages, `count` of them: whether it is the first and the last.
pub fn selection_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    label: &str,
    count: &str,
    [first, last]: [bool; 2],
    theme: &Theme,
    on_press: F,
) -> impl WidgetView<State> + use<State, F> {
    let (palette, sizes) = (&theme.palette, &theme.spacing);
    let corner = |outer: bool| {
        if outer {
            sizes.selection_outer_radius
        } else {
            sizes.selection_radius
        }
    };
    let [left, right] = [first, last].map(corner);
    let inside = flex_row((
        line(label, face(theme), palette.accent_fg),
        line(count, face(theme), palette.selection_count),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(sizes.selection_count_gap));
    let fill = Fill {
        colors: [palette.button, palette.button_hover],
        corners: [left, right, right, left],
        bar: None,
    };
    pressable(
        high(inside, sizes.selection_padding, theme),
        fill,
        Some(on_press),
    )
}

/// The button to select none.
pub fn selection_cancel<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    label: &str,
    theme: &Theme,
    on_press: F,
) -> impl WidgetView<State> + use<State, F> {
    let (palette, sizes) = (&theme.palette, &theme.spacing);
    let fill = Fill {
        colors: [Color::TRANSPARENT, palette.surface_hover],
        corners: [sizes.selection_radius; 4],
        bar: None,
    };
    let label = line(label, face(theme), palette.accent_text);
    pressable(
        high(label, sizes.selection_cancel_padding, theme),
        fill,
        Some(on_press),
    )
}

/// `inside` in the middle of a button, with `padding` at its sides.
fn high<State: 'static, V: WidgetView<State>>(
    inside: V,
    padding: f64,
    theme: &Theme,
) -> impl WidgetView<State> + use<State, V> {
    zstack((inside,))
        .alignment(UnitPoint::CENTER)
        .padding(sides([padding, 0.0]))
        .height(Length::px(theme.spacing.selection_height))
}
