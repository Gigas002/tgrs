//! Full-width, borderless Telegram Desktop chat list row molecule.

use crate::atoms::label::label;
use xilem::{
    FontWeight, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{LineBreaking, Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{FlexExt, PointerButton, button_any_pointer, flex_col, flex_row, sized_box},
};

use crate::{
    atoms::{avatar::avatar, badge::badge},
    classes::ClassExt,
    icons::svg_icon,
    tokens::Theme,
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
    /// Outgoing read indicator prefix (`""`, `"✓ "`, `"✓✓ "`).
    pub read_check: &'static str,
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
    let time_color = if props.is_selected {
        theme.palette.meta_out
    } else {
        theme.palette.text_secondary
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

    let title_line = flex_row((
        label(props.title.clone())
            .text_size(theme.typography.body)
            .weight(FontWeight::SEMI_BOLD)
            .color(theme.palette.text_primary)
            .line_break_mode(LineBreaking::Clip)
            .flex(1.0),
        online_dot,
        label(format!("{}{}", props.read_check, props.time))
            .text_size(theme.typography.micro)
            .color(time_color),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(6.0))
    .width(Dim::Stretch);

    let draft_prefix = props.draft_label.map(|draft| {
        label(draft)
            .text_size(theme.typography.small)
            .weight(FontWeight::MEDIUM)
            .color(theme.palette.danger)
    });

    let mention_badge = (props.unread_mention_count > 0).then(|| {
        badge(
            "@".to_owned(),
            theme.palette.badge_unread,
            theme.palette.accent_fg,
            theme,
        )
    });

    let unread_badge = (props.unread_count > 0).then(|| {
        let badge_bg = if props.is_selected {
            theme.palette.accent_fg
        } else if props.is_muted {
            theme.palette.badge_muted
        } else {
            theme.palette.badge_unread
        };
        let badge_fg = if props.is_selected {
            theme.palette.surface_selected
        } else {
            theme.palette.accent_fg
        };
        badge(props.unread_count.to_string(), badge_bg, badge_fg, theme)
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
        label(props.snippet)
            .text_size(theme.typography.small)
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

    let inner_w = (props.row_width - 24.0).max(160.0);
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
        .with_class(class)
        .corner_radius(Length::px(0.0))
        .padding(Padding::from_vh(Length::px(9.0), Length::px(12.0))),
    )
    .width(Length::px(props.row_width))
}
