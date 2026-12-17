//! Composite Xilem views (molecules) styled after official Telegram Desktop.

use xilem::{
    FontWeight, ImageBrush, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{
            LineBreaking, Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{
        FlexExt, ObjectFit, PointerButton, button, button_any_pointer, flex_col, flex_row, image,
        label, portal, prose, sized_box,
    },
};

use crate::{
    atoms::{
        avatar, avatar_color, badge, chip_button, h_divider, heading_label, initials_of,
        muted_label, svg_icon_button,
    },
    classes::ClassExt,
    icons::{Icon, IconTone, svg_icon},
    max_width::max_width,
    tokens::Theme,
};

/// Plain display data for one chat row in the sidebar.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatRowProps {
    /// Numeric id (for deterministic avatar tint).
    pub id: i64,
    /// Chat display title.
    pub title: String,
    /// Last message preview snippet.
    pub snippet: String,
    /// Formatted last-message time.
    pub time: String,
    /// Unread message count.
    pub unread_count: i32,
    /// Whether notifications are muted for this chat.
    pub is_muted: bool,
    /// Whether this chat is pinned.
    pub is_pinned: bool,
    /// Whether this chat is currently open.
    pub is_selected: bool,
    /// Whether there is an unsent draft.
    pub has_draft: bool,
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

    let title_line = flex_row((
        label(props.title.clone())
            .text_size(theme.typography.body)
            .weight(FontWeight::SEMI_BOLD)
            .color(theme.palette.text_primary)
            .line_break_mode(LineBreaking::Clip)
            .flex(1.0),
        label(props.time)
            .text_size(theme.typography.micro)
            .color(time_color),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(6.0))
    .width(Dim::Stretch);

    let snippet_text = if props.has_draft {
        format!("Draft: {}", props.snippet)
    } else {
        props.snippet
    };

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
        let tone = if props.is_selected {
            IconTone::OnOutgoing
        } else {
            IconTone::Muted
        };
        svg_icon(Icon::Pin, tone, 14.0)
    });

    let bottom_line = flex_row((
        label(snippet_text)
            .text_size(theme.typography.small)
            .color(snippet_color)
            .line_break_mode(LineBreaking::Clip)
            .flex(1.0),
        unread_badge,
        pin_icon,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(6.0))
    .width(Dim::Stretch);

    let avatar_view = theme
        .show_avatars
        .then(|| avatar(initials_of(&props.title), avatar_color(props.id), theme));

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

/// Plain display data for one message bubble in the chat timeline.
#[derive(Debug, Clone)]
pub struct MessageCardProps {
    /// Numeric sender id (for Telegram-style per-sender name color).
    pub sender_id: i64,
    /// Sender display name (shown on incoming messages; hidden on outgoing and grouped messages).
    pub sender: String,
    /// Whether this message continues a consecutive group from the same sender.
    pub is_grouped: bool,
    /// Optional reply quote `(sender_name, snippet)`.
    pub reply_preview: Option<(String, String)>,
    /// Optional forward origin label.
    pub forward_origin: Option<String>,
    /// Main message body text.
    pub text: String,
    /// Optional media/attachment summary (hidden when an inline preview or sticker is rendered cleanly).
    pub media_label: Option<String>,
    /// Optional decoded inline preview image (photo, GIF thumbnail, video thumbnail, or sticker).
    pub preview_image: Option<ImageBrush>,
    /// Display size `(width, height)` in logical pixels for `preview_image`.
    pub preview_size: (f64, f64),
    /// Whether this message is a sticker (transparent background, floating timestamp pill).
    pub is_sticker: bool,
    /// Formatted timestamp + edited/read indicators (`22:24 ✓✓`).
    pub meta: String,
    /// Formatted reaction pills (`"👍 3"`).
    pub reactions: Vec<String>,
    /// Whether this message was sent by the current user (right-aligned blue bubble).
    pub is_outgoing: bool,
    /// Whether this message is currently selected for actions.
    pub is_selected: bool,
    /// Whether the message has openable media.
    pub can_open_media: bool,
    /// First clickable link in the message.
    pub first_link: Option<String>,
    /// Maximum bubble width in logical pixels (official `tdesktop` `st::msgMaxWidth = 430.0`).
    pub max_bubble_width: f64,
}

/// Telegram Desktop-style message bubble: incoming left-aligned dark blue-gray,
/// outgoing right-aligned Telegram blue, timestamp at bottom-right.
pub fn message_card<
    State: 'static,
    FSel: Fn(&mut State) + Send + Sync + 'static,
    FMedia: Fn(&mut State) + Send + Sync + 'static,
    FLink: Fn(&mut State) + Send + Sync + 'static,
>(
    props: MessageCardProps,
    theme: Theme,
    on_select: FSel,
    on_open_media: FMedia,
    on_open_link: FLink,
) -> impl WidgetView<State> + use<State, FSel, FMedia, FLink> {
    state_sel_card(props, theme, on_select, on_open_media, on_open_link)
}

fn state_sel_card<
    State: 'static,
    FSel: Fn(&mut State) + Send + Sync + 'static,
    FMedia: Fn(&mut State) + Send + Sync + 'static,
    FLink: Fn(&mut State) + Send + Sync + 'static,
>(
    props: MessageCardProps,
    theme: Theme,
    on_select: FSel,
    on_open_media: FMedia,
    on_open_link: FLink,
) -> impl WidgetView<State> + use<State, FSel, FMedia, FLink> {
    let transparent_sticker = props.is_sticker && props.preview_image.is_some();
    let bubble_bg = if props.is_selected {
        theme.palette.bubble_selected
    } else if transparent_sticker {
        xilem::Color::TRANSPARENT
    } else if props.is_outgoing {
        theme.palette.bubble_out
    } else {
        theme.palette.bubble_in
    };
    let meta_color = if props.is_outgoing {
        theme.palette.meta_out
    } else {
        theme.palette.meta_in
    };

    // Telegram Desktop never prints "You" above outgoing messages, omits repeated sender
    // names within a consecutive author group, and colors incoming names by user id.
    let sender_line =
        (!props.is_outgoing && !props.is_grouped && !transparent_sticker).then(|| {
            label(props.sender)
                .text_size(theme.typography.small)
                .weight(FontWeight::SEMI_BOLD)
                .color(avatar_color(props.sender_id))
        });

    let forward = props.forward_origin.map(|orig| {
        label(format!("Forwarded from {orig}"))
            .text_size(theme.typography.micro)
            .color(theme.palette.accent_text)
    });

    let reply = props.reply_preview.map(|(reply_sender, quote)| {
        flex_row((
            sized_box(label(""))
                .width(Length::px(2.0))
                .height(Dim::Stretch)
                .background_color(theme.palette.accent_text)
                .corner_radius(Length::px(1.0)),
            flex_col((
                label(reply_sender)
                    .text_size(theme.typography.micro)
                    .weight(FontWeight::SEMI_BOLD)
                    .color(theme.palette.accent_text),
                label(quote)
                    .text_size(theme.typography.micro)
                    .color(theme.palette.text_secondary)
                    .line_break_mode(LineBreaking::Clip),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::px(1.0)),
        ))
        .gap(Length::px(6.0))
        .padding(Padding::from_vh(Length::px(3.0), Length::px(8.0)))
        .background_color(xilem::Color::from_rgba8(0x0E, 0x16, 0x21, 0x55))
        .corner_radius(Length::px(6.0))
    });

    let (pw, ph) = props.preview_size;
    let preview = props.preview_image.map(|brush| {
        sized_box(image(brush).fit(ObjectFit::Contain))
            .width(Length::px(pw))
            .height(Length::px(ph))
            .corner_radius(Length::px(if props.is_sticker { 0.0 } else { 8.0 }))
    });

    let media_bar = (!transparent_sticker)
        .then_some(props.media_label)
        .flatten()
        .map(|ml| {
            let open_btn = props
                .can_open_media
                .then(|| chip_button("Open".to_owned(), false, theme, on_open_media));
            flex_row((muted_label(ml, theme), open_btn))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(Length::px(theme.spacing.sm))
        });

    let body = (!props.text.is_empty() && !transparent_sticker).then(|| {
        prose(props.text)
            .text_size(theme.typography.body)
            .color(theme.palette.text_primary)
    });

    let link_btn = props.first_link.map(|url| {
        let short = if url.chars().count() > 48 {
            let cut: String = url.chars().take(48).collect();
            format!("{cut}…")
        } else {
            url
        };
        let link_inner = flex_row((
            svg_icon(Icon::Link, IconTone::Accent, 14.0),
            label(short)
                .text_size(theme.typography.small)
                .color(theme.palette.accent_text),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(5.0));

        button(link_inner, on_open_link)
            .with_class("bubble-action")
            .corner_radius(Length::px(6.0))
            .padding(Padding::from_vh(Length::px(3.0), Length::px(6.0)))
    });

    let reactions_row = (!props.reactions.is_empty()).then(|| {
        let pills: Vec<_> = props
            .reactions
            .into_iter()
            .map(|r| {
                badge(
                    r,
                    theme.palette.surface_elevated,
                    theme.palette.text_primary,
                    theme,
                )
            })
            .collect();
        flex_row(pills).gap(Length::px(4.0))
    });

    let (footer_fg, footer_bg, footer_pad, footer_radius) = if transparent_sticker {
        (
            theme.palette.text_primary,
            theme.palette.date_pill,
            Padding::from_vh(Length::px(2.0), Length::px(7.0)),
            Length::px(10.0),
        )
    } else {
        (
            meta_color,
            xilem::Color::TRANSPARENT,
            Padding::all(Length::px(0.0)),
            Length::px(0.0),
        )
    };
    let footer_label = sized_box(
        label(props.meta)
            .text_size(theme.typography.micro)
            .color(footer_fg),
    )
    .padding(footer_pad)
    .background_color(footer_bg)
    .corner_radius(footer_radius);

    let footer = flex_row((footer_label,))
        .main_axis_alignment(MainAxisAlignment::End)
        .cross_axis_alignment(CrossAxisAlignment::Center);

    let pad = if transparent_sticker {
        Padding::all(Length::px(2.0))
    } else {
        Padding::from_vh(Length::px(7.0), Length::px(12.0))
    };

    let bubble = max_width(
        props.max_bubble_width,
        button_any_pointer(
            flex_col((
                sender_line,
                forward,
                reply,
                preview,
                media_bar,
                body,
                link_btn,
                reactions_row,
                footer,
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::px(3.0))
            .padding(pad)
            .background_color(bubble_bg)
            .corner_radius(Length::px(theme.spacing.radius)),
            move |s: &mut State, btn| {
                if btn == Some(PointerButton::Secondary) {
                    on_select(s);
                }
            },
        )
        .with_class("bubble-hit")
        .padding(Padding::all(Length::px(0.0)))
        .corner_radius(Length::px(theme.spacing.radius)),
    );

    let align = if props.is_outgoing {
        MainAxisAlignment::End
    } else {
        MainAxisAlignment::Start
    };
    let top_pad = if props.is_grouped { 2.0 } else { 7.0 };

    flex_row((bubble,))
        .main_axis_alignment(align)
        .padding(Padding {
            left: Length::px(16.0),
            right: Length::px(16.0),
            top: Length::px(top_pad),
            bottom: Length::px(1.0),
        })
        .width(Dim::Stretch)
}

/// Reusable modal/drawer container matching Telegram Desktop's right-hand info/drawer panel.
pub fn modal_shell<
    State: 'static,
    Body: WidgetView<State> + 'static,
    F: Fn(&mut State) + Send + Sync + 'static,
>(
    title: String,
    subtitle: Option<String>,
    body: Body,
    theme: Theme,
    on_close: F,
) -> impl WidgetView<State> + use<State, Body, F> {
    let header = flex_row((
        flex_col((
            heading_label(title, theme),
            subtitle.map(|s| muted_label(s, theme)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(2.0))
        .flex(1.0),
        svg_icon_button(Icon::Close, false, on_close),
    ))
    .main_axis_alignment(MainAxisAlignment::SpaceBetween)
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .padding(Padding::from_vh(Length::px(10.0), Length::px(14.0)))
    .background_color(theme.palette.surface);

    flex_col((
        header,
        h_divider(theme),
        portal(
            flex_col((body,))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .padding(Length::px(12.0)),
        )
        .constrain_horizontal(true)
        .flex(1.0),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(0.0))
    .background_color(theme.palette.surface)
}

/// Clean flat clickable row for Telegram Desktop menus, drawers, and lists, with hover feedback.
pub fn action_row<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    primary: String,
    secondary: Option<String>,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let content = flex_col((
        label(primary)
            .text_size(theme.typography.body)
            .color(theme.palette.text_primary),
        secondary.map(|s| muted_label(s, theme)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(2.0))
    .width(Dim::Stretch);

    button(content, on_click)
        .with_class("action-row")
        .corner_radius(Length::px(8.0))
        .padding(Padding::from_vh(Length::px(9.0), Length::px(12.0)))
        .width(Dim::Stretch)
}
