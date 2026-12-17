//! Typography label atoms (heading and muted secondary labels).

use xilem::{FontWeight, WidgetView, style::Style, view::label};

use crate::tokens::Theme;

/// Secondary muted label (timestamps, snippets, subtitles).
pub fn muted_label<State: 'static>(
    text: String,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    label(text)
        .font(theme.font_family())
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
        .font(theme.font_family())
        .text_size(theme.typography.heading)
        .weight(FontWeight::SEMI_BOLD)
        .color(theme.palette.text_primary)
        .line_break_mode(xilem::masonry::properties::LineBreaking::Clip)
}
