//! A dot after how long a voice or round video message is: nobody has played it.

use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::{layout::Length, properties::Padding},
    style::Style as _,
    view::{flex_row, sized_box, zstack},
};

/// How large it is.
const SIZE: f64 = 7.0;
/// How far it is from the words.
const SKIP: f64 = 5.0;
/// How far its middle is under that of the words, twice.
const DOWN: f64 = 1.0;

/// `words`, and a dot of this color after them, if there is one.
pub fn with_dot<State: 'static, V: WidgetView<State>>(
    words: V,
    dot: Option<Color>,
) -> Box<AnyWidgetView<State>> {
    let Some(color) = dot else {
        return words.boxed();
    };
    let dot = zstack::<State, (), _>(())
        .background_color(color)
        .corner_radius(Length::px(SIZE / 2.0))
        .dims((Length::px(SIZE), Length::px(SIZE)));
    let dot = sized_box(dot).padding(Padding {
        top: Length::px(DOWN),
        ..Padding::ZERO
    });
    flex_row((words, dot)).gap(Length::px(SKIP)).boxed()
}
