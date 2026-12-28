//! Reusable modal/drawer container molecule matching Telegram Desktop panels.

use xilem::{
    WidgetView,
    masonry::{
        layout::Length,
        properties::{
            Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style as _,
    view::{FlexExt, flex_col, flex_row, portal},
};

use crate::{
    atoms::{
        button::svg_icon_button,
        divider::separator,
        label::{panel_subtitle, panel_title},
    },
    tokens::{Style, Theme},
};

/// An optional boxed callback for a header action such as navigating back.
pub type HeaderCallback<State> = Box<dyn Fn(&mut State) + Send + Sync>;

/// The panel beside the chat, looking as `style` says if it is a menu.
pub fn modal_shell<
    State: 'static,
    Body: WidgetView<State> + 'static,
    F: Fn(&mut State) + Send + Sync + 'static,
>(
    title: String,
    subtitle: Option<String>,
    body: Body,
    theme: Theme,
    style: Option<Style>,
    on_back: Option<HeaderCallback<State>>,
    on_close: F,
) -> impl WidgetView<State> + use<State, Body, F> {
    let style = style.unwrap_or_default();
    let look = Style {
        background: style.background.or(Some(theme.palette.surface)),
        padding: None,
        ..style
    };
    let back = on_back.map(|cb| svg_icon_button(theme.icons.back, false, theme, cb));
    let header = flex_row((
        back,
        flex_col((
            panel_title(title, theme),
            subtitle.map(|s| panel_subtitle(s, false, theme)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(2.0))
        .flex(1.0),
        svg_icon_button(theme.icons.close, false, theme, on_close),
    ))
    .main_axis_alignment(MainAxisAlignment::SpaceBetween)
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(6.0))
    .padding(Padding::from_vh(Length::px(10.0), Length::px(14.0)));

    let panel = flex_col((
        header,
        separator(theme),
        portal(
            flex_col((body,))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .padding(Length::px(12.0)),
        )
        .constrain_horizontal(true)
        .flex(1.0),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::ZERO);
    look.frame(panel, [0.0; 2], &theme.palette)
}
