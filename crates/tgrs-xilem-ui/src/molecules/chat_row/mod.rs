//! Full-width, borderless Telegram Desktop chat list row molecule.

use crate::atoms::label::{label, lettered};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{LineBreaking, types::CrossAxisAlignment},
    },
    style::Style,
    view::{FlexExt, PointerButton, button_any_pointer, flex_col, flex_row, sized_box},
};

use crate::{
    atoms::{
        avatar::avatar,
        badge::{badge, unread_colors},
    },
    classes::ClassExt,
    icons::svg_icon,
    tokens::{Control, Theme},
};

/// Plain display data for one chat row in the sidebar.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatRowProps {
    /// Numeric id (for deterministic avatar tint).
    pub id: i64,
    /// The title's initials, for the avatar.
    pub initials: String,
    /// Chat display title.
    pub title: String,
    /// Last message preview snippet.
    pub snippet: String,
    /// Formatted last-message time.
    pub time: String,
    /// Unread message count.
    pub unread_count: i32,
    /// Unread mentions count (`@` badge).
    pub unread_mention_count: i32,
    /// Outgoing read-receipt SVG icon (when outgoing).
    pub read_icon: Option<&'static str>,
    /// Whether notifications are muted for this chat.
    pub is_muted: bool,
    /// Whether this chat is pinned.
    pub is_pinned: bool,
    /// Whether this chat is currently open.
    pub is_selected: bool,
    /// Whether the other party is currently online.
    pub is_online: bool,
    /// Before the snippet when it is an unsent draft, e.g. `Draft:`.
    pub draft_label: Option<String>,
    /// Sidebar width in logical pixels so rows span edge-to-edge without overflowing.
    pub row_width: f64,
}

/// Full-width, borderless Telegram Desktop chat list row with native hover state.
///
/// Primary (left) click opens the chat via `on_select`; secondary (right) click
/// opens the chat context menu via `on_context`.
pub fn chat_row<
    State: 'static,
    FSel: Fn(&mut State) + Send + Sync + 'static,
    FCtx: Fn(&mut State) + Send + Sync + 'static,
>(
    props: ChatRowProps,
    theme: Theme,
    on_select: FSel,
    on_context: FCtx,
) -> impl WidgetView<State> + use<State, FSel, FCtx> {
    let class = if props.is_selected {
        "chat-row-selected"
    } else {
        "chat-row"
    };
    let style = theme.controls.get(Control::ChatRow);
    let name_color = style.foreground.filter(|_| !props.is_selected);
    let time_color = if props.is_selected {
        theme.palette.meta_out
    } else {
        theme.palette.text_date
    };
    let snippet_color = if props.is_selected {
        theme.palette.text_primary
    } else {
        theme.palette.text_secondary
    };

    let online_dot = props.is_online.then(|| {
        sized_box(label(""))
            .width(Length::px(8.0))
            .height(Length::px(8.0))
            .background_color(theme.palette.online)
            .corner_radius(Length::px(4.0))
    });

    let read_svg = props.read_icon.map(|icon| svg_icon(icon, time_color, 13.0));

    let title_line = flex_row((
        lettered(props.title.clone(), theme.faces.chat_name)
            .color(name_color.unwrap_or(theme.palette.text_primary))
            .line_break_mode(LineBreaking::Clip)
            .flex(1.0),
        online_dot,
        read_svg,
        lettered(props.time, theme.faces.time).color(time_color),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(6.0))
    .width(Dim::Stretch);

    let draft_prefix = props
        .draft_label
        .map(|draft| lettered(draft, theme.faces.chat_preview).color(theme.palette.draft));

    let mention_badge = (props.unread_mention_count > 0)
        .then(|| badge("@".to_owned(), unread_colors(false, false, theme), theme));

    let unread_badge = (props.unread_count > 0).then(|| {
        let colors = unread_colors(props.is_selected, props.is_muted, theme);
        badge(props.unread_count.to_string(), colors, theme)
    });

    let pin_icon = (props.unread_count == 0 && props.is_pinned).then(|| {
        let color = if props.is_selected {
            theme.palette.meta_out
        } else {
            theme.palette.text_secondary
        };
        svg_icon(theme.icons.pin, color, 14.0)
    });

    let bottom_line = flex_row((
        draft_prefix,
        lettered(props.snippet, theme.faces.chat_preview)
            .color(snippet_color)
            .line_break_mode(LineBreaking::Clip)
            .flex(1.0),
        mention_badge,
        unread_badge,
        pin_icon,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(6.0))
    .width(Dim::Stretch);

    let avatar_view = theme
        .show_avatars
        .then(|| avatar(props.initials.clone(), theme.palette.peer(props.id), theme));

    let [pad, _] = style.padding.unwrap_or([12.0, 9.0]);
    let around = 2.0 * (pad + style.line(&theme.palette).0);
    let inner_w = (props.row_width - around).max(160.0);
    let text_col_w = if theme.show_avatars {
        (inner_w - 42.0 - 11.0).max(100.0)
    } else {
        inner_w
    };

    let inner = flex_row((
        avatar_view,
        sized_box(
            flex_col((title_line, bottom_line))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::px(3.0)),
        )
        .width(Length::px(text_col_w)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(11.0))
    .width(Length::px(inner_w));

    sized_box(
        button_any_pointer(inner, move |s: &mut State, btn| match btn {
            Some(PointerButton::Secondary) => on_context(s),
            None | Some(PointerButton::Primary) => on_select(s),
            _ => {}
        })
        .with_class(class),
    )
    .width(Length::px(props.row_width))
}
