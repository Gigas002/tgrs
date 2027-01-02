//! A day between messages, or a notice over the chat's background.

use xilem::{
    WidgetView,
    masonry::{layout::Length, properties::Padding},
    style::Style,
    view::sized_box,
};

use crate::{
    atoms::line::line,
    tokens::{Face, Theme},
};

/// `text` (e.g. `Today`) on a pill.
pub fn date_pill<State: 'static>(text: &str, theme: Theme) -> impl WidgetView<State> + use<State> {
    let sizes = theme.spacing;
    let face = Face::new(None, sizes.service_text as f32, true);
    sized_box(line(text, face, theme.palette.service_color))
        .padding(Padding {
            left: Length::px(sizes.service_x),
            right: Length::px(sizes.service_x),
            top: Length::px(sizes.service_top),
            bottom: Length::px(sizes.service_bottom),
        })
        .background_color(theme.palette.date_pill)
        .corner_radius(Length::px(sizes.pill))
}
