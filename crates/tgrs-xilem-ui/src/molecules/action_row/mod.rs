//! A line of a list with more about it under it.

use xilem::{
    AnyWidgetView, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{LineBreaking, types::CrossAxisAlignment},
    },
    style::Style,
    view::{flex_col, flex_row, sized_box},
};

use crate::{
    atoms::{
        label::{lettered, muted_paragraph},
        push_button::button,
    },
    classes::ClassExt,
    icons::svg_icon,
    tokens::{Theme, sides},
};

/// At the sides of a line, and over and under it.
pub(crate) const AROUND: [f64; 2] = [12.0, 9.0];

/// What a line says.
#[derive(Debug, Clone, Default)]
pub struct ActionRow {
    /// The SVG before it.
    pub icon: Option<&'static str>,
    /// What it is.
    pub title: String,
    /// More about it; may be empty.
    pub subtitle: String,
}

/// `row`, which does `on_click` when it is clicked, if there is that.
pub fn action_row<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    row: ActionRow,
    theme: Theme,
    on_click: Option<F>,
) -> Box<AnyWidgetView<State>> {
    let icon = row.icon;
    let icon = icon.map(|svg| svg_icon(svg, theme.palette.text_secondary, 16.0));
    let title = lettered(row.title, theme.text(theme.typography.body))
        .color(theme.palette.text_primary)
        .line_break_mode(LineBreaking::WordWrap);
    let subtitle = Some(row.subtitle).filter(|words| !words.is_empty());
    let subtitle = subtitle.map(|words| muted_paragraph(words, theme));
    let content = flex_col((flex_row((icon, title)).gap(Length::px(8.0)), subtitle))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(2.0))
        .width(Dim::Stretch);
    match on_click {
        Some(on_click) => button(content, on_click)
            .with_class("action-row")
            .width(Dim::Stretch)
            .boxed(),
        None => sized_box(content)
            .padding(sides(AROUND))
            .width(Dim::Stretch)
            .boxed(),
    }
}
