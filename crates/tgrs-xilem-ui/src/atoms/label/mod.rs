//! Typography label atoms (heading and muted secondary labels).

use xilem::{
    FontWeight, WidgetView,
    masonry::core::ArcStr,
    style::Style,
    view::{self, Label},
};

use crate::tokens::{Theme, font::font_family};

/// Text in the app's font: what every text is made with.
pub fn label(text: impl Into<ArcStr>) -> Label {
    view::label(text).font(font_family())
}

/// Secondary muted label (timestamps, snippets, subtitles).
pub fn muted_label<State: 'static>(
    text: String,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    label(text)
        .text_size(theme.typography.small)
        .color(theme.palette.text_secondary)
        .line_break_mode(xilem::masonry::properties::LineBreaking::Clip)
}

/// Heading label for headers and modals.
pub fn heading_label<State: 'static>(
    text: String,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    label(text)
        .text_size(theme.typography.heading)
        .weight(FontWeight::SEMI_BOLD)
        .color(theme.palette.text_primary)
        .line_break_mode(xilem::masonry::properties::LineBreaking::Clip)
}
