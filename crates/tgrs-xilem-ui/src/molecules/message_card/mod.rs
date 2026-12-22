//! Telegram Desktop-style message bubble molecule.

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
    view::{FlexExt, ObjectFit, button, flex_col, flex_row, image, label, prose, sized_box},
};

use crate::{
    atoms::{avatar::avatar_sized, button::chip_button, label::muted_label},
    classes::ClassExt,
    icons::svg_icon,
    max_width::max_width,
    tokens::Theme,
};

/// Plain display data for one message bubble in the chat timeline.
#[derive(Debug, Clone)]
pub struct MessageCardProps {
    /// Numeric sender id (for Telegram-style per-sender name color).
    pub sender_id: i64,
    /// Sender display name (shown on incoming messages; hidden on outgoing and grouped messages).
    pub sender: String,
    /// The sender's initials, for the avatar.
    pub initials: String,
    /// Whether this message continues a consecutive group from the same sender.
    pub is_grouped: bool,
    /// True when this is the final message in a consecutive sender group (anchors incoming group avatar).
    pub is_last_in_group: bool,
    /// True when rendered inside a multi-user group chat.
    pub is_group_chat: bool,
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
    /// Interactive reaction pills `(emoji, label, chosen)`.
    pub reactions: Vec<(String, String, bool)>,
    /// Whether this message was sent by the current user (right-aligned blue bubble).
    pub is_outgoing: bool,
    /// Whether this message is currently selected or highlighted.
    pub is_selected: bool,
    /// Whether the chat timeline is currently in multi-select mode.
    pub is_multi_select: bool,
    /// Whether the message has openable media.
    pub can_open_media: bool,
    /// First clickable link in the message.
    pub first_link: Option<String>,
    /// Maximum bubble width in logical pixels (official `tdesktop` `st::msgMaxWidth = 430.0`).
    pub max_bubble_width: f64,
}

/// Telegram Desktop-style message bubble: incoming left-aligned dark blue-gray,
/// outgoing right-aligned Telegram blue, selectable body text, clickable reply quote,
/// clickable reaction pills, and timestamp/action trigger at bottom-right.
#[allow(clippy::too_many_arguments)]
pub fn message_card<
    State: 'static,
    FSel: Fn(&mut State) + Send + Sync + 'static,
    FMedia: Fn(&mut State) + Send + Sync + 'static,
    FLink: Fn(&mut State) + Send + Sync + 'static,
    FReact: Fn(&mut State, String) + Clone + Send + Sync + 'static,
    FReply: Fn(&mut State) + Send + Sync + 'static,
>(
    props: MessageCardProps,
    theme: Theme,
    on_select: FSel,
    on_open_media: FMedia,
    on_open_link: FLink,
    on_react: FReact,
    on_reply_click: FReply,
) -> impl WidgetView<State> + use<State, FSel, FMedia, FLink, FReact, FReply> {
    state_sel_card(
        props,
        theme,
        on_select,
        on_open_media,
        on_open_link,
        on_react,
        on_reply_click,
    )
}

#[allow(clippy::too_many_arguments)]
fn state_sel_card<
    State: 'static,
    FSel: Fn(&mut State) + Send + Sync + 'static,
    FMedia: Fn(&mut State) + Send + Sync + 'static,
    FLink: Fn(&mut State) + Send + Sync + 'static,
    FReact: Fn(&mut State, String) + Clone + Send + Sync + 'static,
    FReply: Fn(&mut State) + Send + Sync + 'static,
>(
    props: MessageCardProps,
    theme: Theme,
    on_select: FSel,
    on_open_media: FMedia,
    on_open_link: FLink,
    on_react: FReact,
    on_reply_click: FReply,
) -> impl WidgetView<State> + use<State, FSel, FMedia, FLink, FReact, FReply> {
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
    let sender_initials = props.initials.clone();
    let sender_line =
        (!props.is_outgoing && !props.is_grouped && !transparent_sticker).then(|| {
            label(props.sender)
                .text_size(theme.typography.small)
                .weight(FontWeight::SEMI_BOLD)
                .color(theme.palette.peer(props.sender_id))
        });

    let forward = props.forward_origin.map(|orig| {
        label(format!("Forwarded from {orig}"))
            .text_size(theme.typography.micro)
            .color(theme.palette.accent_text)
    });

    let reply = props.reply_preview.map(|(reply_sender, quote)| {
        button(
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
            .corner_radius(Length::px(6.0)),
            on_reply_click,
        )
        .with_class("bubble-action")
        .padding(Padding::all(Length::px(0.0)))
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

    // Rendered directly outside any button wrapper so Masonry/Parley supports native
    // mouse drag-selection and Ctrl+C copying inside every message bubble.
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
            svg_icon(theme.icons.link, theme.palette.accent_text, 14.0),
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
            .map(|(emoji, text, chosen)| {
                let on_react = on_react.clone();
                let emoji_cb = emoji.clone();
                let bg = if chosen {
                    theme.palette.accent
                } else {
                    theme.palette.surface_elevated
                };
                button(
                    label(text)
                        .text_size(theme.typography.micro)
                        .weight(FontWeight::MEDIUM)
                        .color(theme.palette.text_primary),
                    move |s: &mut State| on_react(s, emoji_cb.clone()),
                )
                .with_class("bubble-action")
                .background_color(bg)
                .corner_radius(Length::px(10.0))
                .padding(Padding::from_vh(Length::px(2.0), Length::px(7.0)))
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

    let (action_icon, action_color) = match (props.is_multi_select, props.is_selected) {
        (true, true) => (theme.icons.check, theme.palette.accent_text),
        (true, false) => (theme.icons.circle, meta_color),
        (false, _) => (theme.icons.more, meta_color),
    };
    let action_btn = button(svg_icon(action_icon, action_color, 14.0), on_select)
        .with_class("bubble-action")
        .corner_radius(Length::px(6.0))
        .padding(Padding::from_vh(Length::px(1.0), Length::px(5.0)));

    let footer = flex_row((footer_label, action_btn))
        .main_axis_alignment(MainAxisAlignment::End)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0));

    let pad = if transparent_sticker {
        Padding::all(Length::px(2.0))
    } else {
        Padding::from_vh(Length::px(7.0), Length::px(12.0))
    };

    let bubble = max_width(
        props.max_bubble_width,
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
    );

    let align = if props.is_outgoing {
        CrossAxisAlignment::End
    } else {
        CrossAxisAlignment::Start
    };
    let top_pad = if props.is_grouped { 2.0 } else { 7.0 };

    let group_avatar: Option<Box<xilem::AnyWidgetView<State>>> =
        (!props.is_outgoing && props.is_group_chat).then(|| {
            if props.is_last_in_group {
                avatar_sized(
                    sender_initials,
                    theme.palette.peer(props.sender_id),
                    33.0,
                    theme,
                )
                .boxed()
            } else {
                sized_box(label("")).width(Length::px(33.0)).boxed()
            }
        });

    // The column is as wide as the row leaves it, so a long bubble wraps in a narrow chat
    let column = flex_col((bubble,)).cross_axis_alignment(align);
    flex_row((group_avatar, column.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::End)
        .gap(Length::px(8.0))
        .padding(Padding {
            left: Length::px(16.0),
            right: Length::px(16.0),
            top: Length::px(top_pad),
            bottom: Length::px(1.0),
        })
        .width(Dim::Stretch)
}
