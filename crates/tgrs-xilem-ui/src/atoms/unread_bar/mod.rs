//! The line over new messages.

use xilem::{
    WidgetView,
    masonry::layout::Dim,
    style::Style,
    view::{sized_box, zstack},
};

use crate::{
    atoms::line::line,
    tokens::{Face, Theme, sides},
};

/// `text` on a line from side to side.
pub fn unread_bar<State: 'static>(text: &str, theme: Theme) -> impl WidgetView<State> + use<State> {
    let sizes = theme.spacing;
    let face = Face::new(None, sizes.unread_bar_text as f32, true);
    let text = line(text, face, theme.palette.unread_bar_color);
    sized_box(zstack((text,)))
        .padding(sides([0.0, sizes.unread_bar_y]))
        .dims((Dim::Stretch, Dim::MaxContent))
        .background_color(theme.palette.unread_bar_bg)
}
