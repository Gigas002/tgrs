//! When a message was sent, and whether it was read.

use xilem::{
    Color, WidgetView,
    masonry::layout::{Length, UnitPoint},
    style::Style,
    view::zstack,
};

use crate::icons::svg_icon;

/// The check marks of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks {
    /// Their SVG.
    pub path: &'static str,
    /// There are two of them.
    pub two: bool,
}

/// `marks` in `color`, `size` high, in the room there is for one and for two; what stands out
/// of that is over what is beside them.
pub(crate) fn check_marks<State: 'static>(
    marks: Marks,
    color: Color,
    size: f64,
    [one, two]: [f64; 2],
) -> impl WidgetView<State> + use<State> {
    let room = if marks.two { two } else { one };
    zstack((svg_icon(marks.path, color, size),))
        .alignment(UnitPoint::LEFT)
        .dims((Length::px(room), Length::px(size)))
}
