//! A box over everything else in the window, for something to choose or to answer.

use xilem::{
    AnyWidgetView, WidgetView,
    masonry::{
        kurbo::Size,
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
        label::{label, lettered},
        scrolled::scrolled,
    },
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
