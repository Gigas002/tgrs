//! A box over everything else in the window, for something to choose or to answer.

use xilem::{
    AnyWidgetView, TextAlign, WidgetView,
    masonry::{
        kurbo::{Point, Size},
        layout::{Dim, Length, UnitPoint},
        properties::{
            LineBreaking, Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{FlexExt, flex_col, flex_row, sized_box, zstack},
};

use crate::{
    atoms::{
        label::{label, lettered, paragraph},
        pressable::{Fill, pressable},
        ripple::Over,
        scrolled::scrolled,
    },
    icons::svg_icon,
    pointer_area::{AreaEvent, keep_clicks, pointer_area},
    tokens::Theme,
};

/// The corners of a box.
const RADIUS: f64 = 8.0;
/// Height of its title.
const TITLE: f64 = 48.0;
/// Height of the search under it.
const SEARCH: f64 = 44.0;
/// Height of the line of buttons under everything.
const BUTTONS: f64 = 54.0;

/// A view of any kind.
type Any<State> = Box<AnyWidgetView<State>>;

/// A box as large as `size` with a `title`, a `search` of what is in it, the `body`, which is
/// scrolled where it is too long, and `buttons`.
pub fn dialog<State: 'static>(
    title: String,
    search: Any<State>,
    body: Vec<Any<State>>,
    buttons: Vec<Any<State>>,
    size: Size,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let line = || {
        sized_box(label(""))
            .dims((Dim::Stretch, Length::px(1.0)))
            .background_color(theme.palette.border)
    };
    let bar = |height| (Dim::Stretch, Length::px(height));
    let title = lettered(title, theme.scaled(16.0, 22.0).bold())
        .color(theme.palette.text_primary)
        .line_break_mode(LineBreaking::Clip);
    let title = flex_row((title.flex(1.0),))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .padding(Padding::from_vh(Length::ZERO, Length::px(24.0)))
        .dims(bar(TITLE));
    let search = flex_row((search.flex(1.0),))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .dims(bar(SEARCH));
    let body = flex_col(body)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .padding(Padding::from_vh(Length::px(12.0), Length::ZERO));
    let buttons = flex_row(buttons)
        .main_axis_alignment(MainAxisAlignment::End)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(8.0))
        .padding(Padding::from_vh(Length::ZERO, Length::px(12.0)))
        .dims(bar(BUTTONS));
    let body = scrolled(body);
    let all = flex_col((title, search, line(), body.flex(1.0), line(), buttons));
    let all = all
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO);
    sized_box(all)
        .dims((Length::px(size.width), Length::px(size.height)))
        .background_color(theme.palette.surface)
        .corner_radius(Length::px(RADIUS))
}

/// A question in a box: the `text` of it, `check` under that if there is something to choose,
/// and `buttons`, the last of which says yes.
pub fn question<State: 'static>(
    text: &str,
    check: Option<Any<State>>,
    buttons: Vec<Any<State>>,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    /// How wide it is.
    const WIDTH: f64 = 320.0;
    /// Between the text and what is to be checked.
    const GAP: f64 = 20.0;

    let words = paragraph(
        text,
        theme.scaled(14.0, 22.0),
        theme.palette.text_primary,
        TextAlign::Start,
    );
    let words = flex_col((words, check))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(GAP))
        .padding(Padding {
            top: Length::px(22.0),
            bottom: Length::px(8.0),
            ..Padding::horizontal(Length::px(24.0))
        });
    let buttons = flex_row(buttons)
        .main_axis_alignment(MainAxisAlignment::End)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(6.0))
        .padding(Padding::horizontal(Length::px(10.0)))
        .dims((Dim::Stretch, Length::px(BUTTONS)));
    let all = flex_col((words, buttons))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO);
    sized_box(all)
        .dims((Length::px(WIDTH), Dim::MaxContent))
        .background_color(theme.palette.surface)
        .corner_radius(Length::px(RADIUS))
}

/// Something to check in a [`question`], with the SVG `mark` in it if it is.
pub fn checkbox<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    label: &str,
    mark: Option<&'static str>,
    theme: Theme,
    on_press: F,
) -> impl WidgetView<State> + use<State, F> {
    const SIZE: f64 = 22.0;
    /// How far a wave goes over the square.
    const AROUND: f64 = 8.0;

    let palette = theme.palette;
    let square = zstack((mark.map(|path| svg_icon(path, palette.accent_fg, 18.0)),))
        .alignment(UnitPoint::CENTER)
        .corner_radius(Length::px(3.0));
    let square = match mark {
        Some(_) => square.background_color(palette.accent).boxed(),
        None => square.border(palette.dialog_check, Length::px(2.0)).boxed(),
    };
    let square = sized_box(square).dims((Length::px(SIZE), Length::px(SIZE)));
    let face = theme.scaled(14.0, SIZE as f32);
    let label = paragraph(label, face, palette.text_primary, TextAlign::Start);
    let line = flex_row((square, label.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(12.0))
        .width(Dim::Stretch);
    let square = Over::At(Point::new(-AROUND, -AROUND), SIZE + 2.0 * AROUND);
    let fill = Fill {
        ripple: theme.ripple(palette.ripple).over(square),
        ..Fill::NONE
    };
    pressable(line, fill, Some(on_press))
}

/// `dialog` in the middle of the window, over all of it, which is darker behind it; a press
/// there does `on_leave`.
pub fn over_window<State: 'static>(
    dialog: impl WidgetView<State>,
    theme: Theme,
    on_leave: impl Fn(&mut State) + Send + Sync + 'static,
) -> impl WidgetView<State> {
    let behind = sized_box(label(""))
        .dims((Dim::Stretch, Dim::Stretch))
        .background_color(theme.palette.dim);
    let behind = pointer_area(behind, move |state: &mut State, event| {
        if matches!(event, AreaEvent::Press { .. }) {
            on_leave(state);
        }
    })
    .dims((Dim::Stretch, Dim::Stretch));
    zstack((behind, keep_clicks(dialog)))
        .alignment(UnitPoint::CENTER)
        .dims((Dim::Stretch, Dim::Stretch))
}
