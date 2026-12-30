//! Typography label atoms (heading and muted secondary labels).

use xilem::{
    Color, FontWeight, TextAlign, WidgetView,
    masonry::{core::ArcStr, layout::Dim, parley::LineHeight, properties::LineBreaking},
    style::Style,
    view::{self, Label},
};

use crate::tokens::{Face, Theme, font::font_family};

/// Text in the app's font: what every text is made with.
pub fn label(text: impl Into<ArcStr>) -> Label {
    view::label(text).font(font_family())
}

/// Text in `face`.
pub fn lettered(text: impl Into<ArcStr>, face: Face) -> Label {
    let label = view::label(text)
        .font(face.family())
        .text_size(face.size)
        .weight(face.weight);
    match face.line {
        Some(line) => label.line_height(LineHeight::Absolute(line)),
        None => label,
    }
}

/// `words` in `face`, in as many lines as they need and all the width there is.
pub fn paragraph<State: 'static>(
    words: &str,
    face: Face,
    color: Color,
    align: TextAlign,
) -> impl WidgetView<State> + use<State> {
    let words = lettered(words, face).text_alignment(align).color(color);
    words
        .line_break_mode(LineBreaking::WordWrap)
        .width(Dim::Stretch)
}

/// The title of a panel.
pub fn panel_title<State: 'static>(
    text: String,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    lettered(text, theme.faces.panel_title)
        .color(theme.palette.text_primary)
        .line_break_mode(LineBreaking::Clip)
}

/// The line under a panel's title; `active` if it says that something happens now.
pub fn panel_subtitle<State: 'static>(
    text: String,
    active: bool,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    lettered(text, theme.faces.panel_subtitle)
        .color(if active {
            theme.palette.accent_text
        } else {
            theme.palette.text_secondary
        })
        .line_break_mode(LineBreaking::Clip)
}

/// Secondary muted label.
pub fn muted_label<State: 'static>(
    text: String,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    label(text)
        .text_size(theme.typography.small)
        .color(theme.palette.text_secondary)
        .line_break_mode(LineBreaking::Clip)
}

/// A [`muted_label`] in as many lines as it needs.
pub fn muted_paragraph<State: 'static>(
    text: String,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    label(text)
        .text_size(theme.typography.small)
        .color(theme.palette.text_secondary)
        .line_break_mode(LineBreaking::WordWrap)
}

/// `text`, such as a link, that can go on in the next line after any of its characters.
pub fn breakable(text: &str) -> String {
    let mut anywhere = String::with_capacity(text.len() * 4);
    for letter in text.chars() {
        anywhere.push(letter);
        // Room for a break that isn't seen
        anywhere.push('\u{200B}');
    }
    anywhere
}

/// Heading inside of a panel.
pub fn heading_label<State: 'static>(
    text: String,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    label(text)
        .text_size(theme.typography.heading)
        .weight(FontWeight::SEMI_BOLD)
        .color(theme.palette.text_primary)
        .line_break_mode(LineBreaking::Clip)
}
