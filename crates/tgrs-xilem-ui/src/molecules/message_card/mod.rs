//! Telegram Desktop-style message bubble molecule.

use xilem::{
    Color, FontWeight, ImageBrush, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{
            LineBreaking, Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style as _,
    view::{FlexExt, ObjectFit, button, flex_col, flex_row, image, sized_box},
};

use crate::{
    atoms::{
        avatar::avatar_sized,
        button::text_button,
        label::{label, lettered, muted_label},
        message_text::{MessageText, TextEvent, message_text},
    },
    bubble::{Shape, bubble},
    classes::ClassExt,
    icons::svg_icon,
    pointer_area::{AreaEvent, keep_clicks, pointer_area},
    tokens::{Style, Theme, sides},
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
    /// Optional reply quote `(sender_seed, sender_name, snippet)`.
    pub reply_preview: Option<(Option<i64>, String, String)>,
    /// Optional forward origin label.
    pub forward_origin: Option<String>,
    /// Main message body text.
    pub text: MessageText,
    /// Optional media/attachment summary (hidden when an inline preview or sticker is rendered cleanly).
    pub media_label: Option<String>,
    /// Optional decoded inline preview image (photo, GIF thumbnail, video thumbnail, or sticker).
    pub preview_image: Option<ImageBrush>,
    /// Display size `(width, height)` in logical pixels for `preview_image`.
    pub preview_size: (f64, f64),
    /// Whether this message is a sticker (transparent background, floating timestamp pill).
    pub is_sticker: bool,
    /// Formatted timestamp + edited indicator (`22:24`, `edited 22:24`).
    pub meta: String,
    /// Outgoing read-receipt SVG icon, when outgoing.
    pub read_icon: Option<&'static str>,
    /// Interactive reaction pills `(emoji, label, count, custom, chosen)`.
    pub reactions: Vec<(String, String, i32, bool, bool)>,
    /// Whether this message was sent by the current user (right-aligned blue bubble).
    pub is_outgoing: bool,
    /// Whether this message is currently selected or highlighted.
    pub is_selected: bool,
    /// Whether the chat timeline is currently in multi-select mode.
    pub is_multi_select: bool,
    /// The button that opens the media, e.g. `Open`; none if it can't be.
    pub open_label: Option<String>,
    /// The preview of the link in the message.
    pub link_card: Option<LinkCardProps>,
    /// What to call the link in the message, when there is no preview.
    pub first_link: Option<String>,
}

/// A link preview.
#[derive(Debug, Clone)]
pub struct LinkCardProps {
    /// The site's name; may be empty.
    pub site_name: String,
    /// The page's title; may be empty.
    pub title: String,
    /// The description; may be empty.
    pub description: String,
    /// The thumbnail.
    pub thumbnail: Option<ImageBrush>,
    /// The thumbnail is large, under the text, rather than a square beside it.
    pub large: bool,
}

/// Telegram Desktop-style message bubble: incoming left-aligned dark blue-gray,
/// outgoing right-aligned Telegram blue, selectable body text, clickable reply quote,
/// clickable reaction pills, and timestamp/action trigger at bottom-right. `on_area` hears
/// of the mouse on the message's whole row, `on_text` of it on the text.
#[allow(clippy::too_many_arguments)]
pub fn message_card<
    State: 'static,
    FSel: Fn(&mut State) + Send + Sync + 'static,
    FMedia: Fn(&mut State) + Send + Sync + 'static,
    FLink: Fn(&mut State) + Send + Sync + 'static,
    FReact: Fn(&mut State, String) + Clone + Send + Sync + 'static,
    FReply: Fn(&mut State) + Send + Sync + 'static,
    FText: Fn(&mut State, TextEvent) + Send + Sync + 'static,
    FArea: Fn(&mut State, AreaEvent) + Send + Sync + 'static,
>(
    props: MessageCardProps,
    theme: Theme,
    on_select: FSel,
    on_open_media: FMedia,
    on_open_link: FLink,
    on_react: FReact,
    on_reply_click: FReply,
    on_text: FText,
    on_area: FArea,
) -> impl WidgetView<State> + use<State, FSel, FMedia, FLink, FReact, FReply, FText, FArea> {
    let transparent_sticker = props.is_sticker && props.preview_image.is_some();
    let style = if transparent_sticker {
        Style::default()
    } else {
        theme.controls.bubble(props.is_outgoing)
    };
    // What its text is written with
    let mut inside = theme;
    if let Some(color) = style.foreground {
        inside.palette.text_primary = color;
    }
    let bubble_bg = if transparent_sticker {
        xilem::Color::TRANSPARENT
    } else if props.is_outgoing {
        style.background.unwrap_or(theme.palette.bubble_out)
    } else {
        style.background.unwrap_or(theme.palette.bubble_in)
    };
    let (gaps, palette) = (theme.spacing, theme.palette);
    let reply_bar = if props.is_outgoing {
        palette.reply_bar_out
    } else {
        palette.reply_bar_in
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
            lettered(props.sender, theme.faces.sender).color(theme.palette.peer(props.sender_id))
        });

    let forward = props.forward_origin.map(|orig| {
        label(orig)
            .text_size(theme.typography.small)
            .color(theme.palette.accent_text)
    });

    let reply = props
        .reply_preview
        .map(|(reply_seed, reply_sender, quote)| {
            let sender_color =
                reply_seed.map_or(theme.palette.accent_text, |seed| theme.palette.peer(seed));
            let quote = button(
                flex_row((
                    sized_box(label(""))
                        .width(Length::px(2.0))
                        .height(Dim::Stretch)
                        .background_color(reply_bar)
                        .corner_radius(Length::px(1.0)),
                    flex_col((
                        label(reply_sender)
                            .text_size(theme.typography.small)
                            .weight(FontWeight::SEMI_BOLD)
                            .color(sender_color),
                        label(quote)
                            .text_size(theme.typography.small)
                            .color(theme.palette.text_secondary)
                            .line_break_mode(LineBreaking::Clip),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Start)
                    .gap(Length::px(1.0)),
                ))
                .gap(Length::px(6.0))
                .padding(Padding::from_vh(Length::px(3.0), Length::px(8.0)))
                .background_color(theme.palette.reply_bg)
                .corner_radius(Length::px(6.0)),
                on_reply_click,
            )
            .with_class("bubble-action");
            keep_clicks(quote)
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
                .open_label
                .map(|open| text_button(open, false, theme, on_open_media));
            flex_row((muted_label(ml, theme), open_btn.map(keep_clicks)))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(Length::px(theme.spacing.sm))
        });

    let has_text = !props.text.text.is_empty() && !transparent_sticker;
    let body = has_text.then(|| message_text(props.text, inside, on_text));

    let link: Option<Box<xilem::AnyWidgetView<State>>> = match (props.link_card, props.first_link) {
        (Some(card), _) => {
            let frame = button(link_card(card, reply_bar, inside), on_open_link)
                .with_class("bubble-action");
            Some(keep_clicks(frame).boxed())
        }
        (None, Some(text)) => {
            let line = flex_row((
                svg_icon(theme.icons.link, theme.palette.accent_text, 14.0),
                label(text)
                    .text_size(theme.typography.small)
                    .color(theme.palette.accent_text),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(5.0));
            let line = button(line, on_open_link)
                .with_class("bubble-action")
                .padding(Padding::from_vh(Length::px(3.0), Length::px(6.0)));
            Some(keep_clicks(line).boxed())
        }
        (None, None) => None,
    };

    let reactions_row = (!props.reactions.is_empty()).then(|| {
        let pills: Vec<_> = props
            .reactions
            .into_iter()
            .map(|(emoji, text, count, custom, chosen)| {
                let on_react = on_react.clone();
                let emoji_cb = emoji.clone();
                let bg = if chosen {
                    theme.palette.accent
                } else {
                    theme.palette.surface_elevated
                };
                let star =
                    custom.then(|| svg_icon(theme.icons.star, theme.palette.text_primary, 12.0));
                let display = if custom { count.to_string() } else { text };
                button(
                    flex_row((
                        star,
                        label(display)
                            .text_size(theme.typography.small)
                            .weight(FontWeight::MEDIUM)
                            .color(theme.palette.text_primary),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(Length::px(4.0)),
                    move |s: &mut State| on_react(s, emoji_cb.clone()),
                )
                .with_class("bubble-action")
                .background_color(bg)
                .corner_radius(Length::px(10.0))
                .padding(Padding::from_vh(Length::px(2.0), Length::px(7.0)))
            })
            .collect();
        keep_clicks(flex_row(pills).gap(Length::px(4.0)))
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
    let read_svg = props.read_icon.map(|icon| svg_icon(icon, footer_fg, 13.0));
    let footer_label = sized_box(
        flex_row((
            lettered(props.meta, theme.faces.time).color(footer_fg),
            read_svg,
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(3.0)),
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
        .padding(Padding::from_vh(Length::px(1.0), Length::px(5.0)));

    let footer = flex_row((footer_label, keep_clicks(action_btn)))
        .main_axis_alignment(MainAxisAlignment::End)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0));

    let (pad, radius) = if transparent_sticker {
        ([2.0; 2], 0.0)
    } else {
        let radius = style.radius.unwrap_or(gaps.bubble_radius);
        (
            style.padding.unwrap_or([gaps.bubble_x, gaps.bubble_y]),
            radius,
        )
    };
    // Consecutive bubbles from one sender tighten their inner corners; the last points to who wrote it.
    let small = radius.min(gaps.bubble_tail);
    let tails = theme.bubble_tails;
    let corners = if props.is_outgoing {
        let tr = if props.is_grouped { small } else { radius };
        let br = if !props.is_last_in_group || tails {
            small
        } else {
            radius
        };
        [radius, tr, br, radius]
    } else {
        let tl = if props.is_grouped { small } else { radius };
        let bl = if !props.is_last_in_group || tails {
            small
        } else {
            radius
        };
        [tl, radius, radius, bl]
    };
    let border = style.line(&palette);
    let shape = Shape {
        max_width: gaps.bubble_width,
        corners,
        background: bubble_bg,
        border,
    };

    let content = flex_col((
        sender_line,
        forward,
        reply,
        preview,
        media_bar,
        body,
        link,
        reactions_row,
        footer,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(3.0));
    let bubble = bubble(shape, content.padding(sides(pad.map(|pad| pad + border.0))));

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
                    gaps.message_avatar,
                    theme,
                )
                .boxed()
            } else {
                sized_box(label(""))
                    .width(Length::px(gaps.message_avatar))
                    .boxed()
            }
        });

    // The column is as wide as the row leaves it, so a long bubble wraps in a narrow chat
    let column = flex_col((bubble,)).cross_axis_alignment(align);
    let row = flex_row((group_avatar, column.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::End)
        .gap(Length::px(8.0))
        .padding(Padding {
            left: Length::px(gaps.lg),
            right: Length::px(gaps.lg),
            top: Length::px(top_pad),
            bottom: Length::px(1.0),
        })
        .background_color(if props.is_selected {
            palette.selection_overlay
        } else {
            Color::TRANSPARENT
        })
        .width(Dim::Stretch);
    pointer_area(row, on_area)
}

/// The preview of a link: a colored bar, what the page is, and its picture.
fn link_card<State: 'static>(
    card: LinkCardProps,
    bar: Color,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let line = |text: String, weight: FontWeight, color: Color| {
        (!text.is_empty()).then(|| {
            label(text)
                .text_size(theme.typography.small)
                .weight(weight)
                .color(color)
                .line_break_mode(LineBreaking::WordWrap)
        })
    };
    let palette = theme.palette;
    let texts = flex_col((
        line(card.site_name, FontWeight::SEMI_BOLD, palette.accent_text),
        line(card.title, FontWeight::SEMI_BOLD, palette.text_primary),
        line(card.description, FontWeight::NORMAL, palette.text_secondary),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(2.0));
    let picture = |thumbnail: ImageBrush, width: f64, height: f64| {
        sized_box(image(thumbnail).fit(ObjectFit::Cover))
            .width(Length::px(width))
            .height(Length::px(height))
            .corner_radius(Length::px(6.0))
    };
    let (beside, under) = match card.thumbnail {
        Some(thumbnail) if card.large => (None, Some(picture(thumbnail, 380.0, 190.0))),
        Some(thumbnail) => (Some(picture(thumbnail, 54.0, 54.0)), None),
        None => (None, None),
    };
    let content = flex_col((
        flex_row((texts.flex(1.0), beside))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::px(8.0)),
        under,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(6.0));
    flex_row((
        sized_box(label(""))
            .width(Length::px(2.0))
            .height(Dim::Stretch)
            .background_color(bar),
        content.flex(1.0),
    ))
    .gap(Length::px(8.0))
    .padding(Padding::from_vh(Length::px(6.0), Length::px(8.0)))
    .background_color(palette.reply_bg)
    .corner_radius(Length::px(6.0))
}
