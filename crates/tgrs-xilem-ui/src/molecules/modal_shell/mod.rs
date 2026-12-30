//! What is open beside the chat or in a box over the window: a title with what closes it, and
//! what is under it.

use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::types::CrossAxisAlignment,
    },
    style::Style as _,
    view::{FlexExt, ZStackExt, flex_col, flex_row, portal, zstack},
};

use crate::{
    atoms::{button::svg_icon_button, divider::h_divider, line::line},
    tokens::{Style, Theme, sides},
};

/// An optional boxed callback for a header action such as navigating back.
pub type HeaderCallback<State> = Box<dyn Fn(&mut State) + Send + Sync>;

/// What is over everything.
pub struct Head<State> {
    /// What it is.
    pub title: String,
    /// More about it; may be empty.
    pub subtitle: String,
    /// Its height.
    pub height: f64,
    /// What the button to go back does, if there is one.
    pub on_back: Option<HeaderCallback<State>>,
}

/// `head` over the `body`, which is scrolled where it is too long, looking as `style` says if it
/// is a menu.
pub fn modal_shell<
    State: 'static,
    Body: WidgetView<State> + 'static,
    F: Fn(&mut State) + Send + Sync + 'static,
>(
    head: Head<State>,
    body: Body,
    theme: Theme,
    style: Option<Style>,
    on_close: F,
) -> impl WidgetView<State> + use<State, Body, F> {
    let look = style.map(|style| Style {
        background: style.background.or(Some(theme.palette.surface)),
        padding: None,
        ..style
    });
    let back = head
        .on_back
        .map(|cb| svg_icon_button(theme.icons.back, false, theme, cb));
    let (faces, palette) = (theme.faces, theme.palette);
    let title = line(&head.title, faces.panel_title, palette.text_primary);
    let subtitle = Some(head.subtitle).filter(|words| !words.is_empty());
    let subtitle = subtitle.map(|words| line(&words, faces.panel_subtitle, palette.text_secondary));
    let words = flex_col((title, subtitle))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(1.0))
        .height(Dim::MaxContent);
    let shown = flex_row((
        back,
        words.flex(1.0),
        svg_icon_button(theme.icons.close, false, theme, on_close),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(6.0))
    .padding(sides([14.0, 0.0]))
    .dims((Dim::Stretch, Dim::Stretch));
    let head = zstack((shown, h_divider(theme).alignment(UnitPoint::BOTTOM)))
        .dims((Dim::Stretch, Length::px(head.height)));

    let body = flex_col((body,))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .padding(Length::px(theme.spacing.md));
    let panel = flex_col((head, portal(body).constrain_horizontal(true).flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO);
    look.unwrap_or_default()
        .frame(panel, [0.0; 2], &theme.palette)
}
