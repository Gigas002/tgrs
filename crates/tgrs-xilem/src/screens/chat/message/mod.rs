//! One message of the timeline: its bubble and what is in it.

use tgrs_app::{
    bridge::BackendCommand,
    player::Spot,
    session::{
        Action, Menu, MessageOp,
        view_model::message::{
            AlbumTileVm, BlockquoteVm, CodeBlockVm, LinkCardVm, MediaVm, MessageVm, ReplyVm, album,
        },
    },
    theme::chat::{Links, Quotes, Reactions, Spoilers, TailShape, Time},
};
use tgrs_assets::Icon;
use tgrs_client::syntax::{SyntaxTokenKind, split_spans_by_line};
use tgrs_xilem_ui::{
    arrange::{Item, Place, column, placed, rows},
    atoms::{
        avatar::{Avatar, Face as Picture, avatar},
        button::text_button,
        line::line,
        message_text::{End, Look, MessageText, StyledRun, TextEvent, message_text, still_text},
        message_time::{message_time, time_at_end},
        moving::Shown,
        picture::{contained_under, photo_under},
        pressable::{Fill, pressable},
        reaction::{Reaction, chip, pill},
    },
    classes::ClassExt,
    icons::svg_icon,
    molecules::{
        beside::with_share,
        bubble::{Behind, Bubble, Tail, message_bubble, quote},
        selection::check,
    },
    pointer_area::{AreaEvent, keep_clicks, pointer_area},
    tokens::{Face, Theme, sides},
};
use xilem::{
    Color, ImageBrush, WidgetView,
    masonry::{
        kurbo::{Insets, Size},
        layout::{Dim, Length, UnitPoint},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{FlexExt, ZStackExt, button, flex_row, sized_box, zstack},
};

use super::super::{Any, act, marks};
#[cfg(feature = "bot-keyboards")]
use super::bot_buttons;
use crate::state::AppState;

mod files;
mod pictures;

#[cfg(test)]
mod tests;

/// Corners of what is in a bubble.
const CORNER: f64 = 6.0;
/// The most height the picture of a large preview gets.
const LARGE_THUMBNAIL: f64 = 190.0;
/// The size of that of a small one.
const SMALL_THUMBNAIL: f64 = 54.0;
/// The height of the lines of a small text, for each pixel of its size.
const LINE: f32 = 1.25;

/// Something in a bubble.
type Part = Item<AppState>;

/// The color of the bar beside something quoted in the message.
const fn reply_bar(outgoing: bool, theme: &Theme) -> Color {
    if outgoing {
        theme.palette.reply_bar_out
    } else {
        theme.palette.reply_bar_in
    }
}

/// The color of who the message is forwarded from, and the like.
const fn service_color(outgoing: bool, theme: &Theme) -> Color {
    if outgoing {
        theme.palette.from_out
    } else {
        theme.palette.from_in
    }
}

fn syntax_color(kind: SyntaxTokenKind, theme: &Theme) -> Color {
    let palette = &theme.palette;
    match kind {
        SyntaxTokenKind::Keyword => Color::from_rgb8(0xc7, 0x92, 0xea),
        SyntaxTokenKind::String => Color::from_rgb8(0xc3, 0xe8, 0x8d),
        SyntaxTokenKind::Comment => palette.text_secondary,
        SyntaxTokenKind::Number => Color::from_rgb8(0xf7, 0x8c, 0x6c),
        SyntaxTokenKind::Type => Color::from_rgb8(0xff, 0xcb, 0x6b),
        SyntaxTokenKind::Macro => Color::from_rgb8(0x82, 0xaa, 0xff),
        SyntaxTokenKind::DiffAdd => Color::from_rgb8(0x81, 0xc7, 0x84),
        SyntaxTokenKind::DiffDel => palette.danger,
        SyntaxTokenKind::Punctuation | SyntaxTokenKind::Plain => palette.text_primary,
    }
}

/// The font of small texts, `size` big.
fn small(size: f64) -> Face {
    let size = size as f32;
    Face::new(None, size, false).in_lines(size * LINE)
}

/// `words` in as many lines as they need.
fn paragraph(words: &str, face: Face, color: Color, theme: &Theme) -> Part {
    let look = Look::new(face, color, theme);
    Item::new(Place::Start, still_text(words, Vec::new(), look))
}

/// `view`, as large as this.
fn sized(view: impl WidgetView<AppState>, [wide, high]: [f64; 2]) -> Any {
    let size = (Length::px(wide), Length::px(high));
    sized_box(view).dims(size).boxed()
}

/// What a press that opens `url` does.
fn opens(url: String) -> impl Fn(&mut AppState) + Send + Sync + 'static {
    act(Action::Command(BackendCommand::OpenUrl(url)))
}

/// The time and what happened to the message, at the bubble's right.
fn meta(m: &MessageVm, theme: Theme) -> Part {
    let palette = theme.palette;
    let color = if m.bare {
        palette.text_primary
    } else if m.outgoing {
        palette.meta_out
    } else {
        palette.meta_in
    };
    let marked = if m.bare { color } else { palette.message_sent };
    let time = message_time(&m.time, marks(m.read), [color, marked], theme);
    let time = sized_box(time);
    let time = if m.bare {
        time.padding(sides([7.0, 1.0]))
            .background_color(palette.date_pill)
            .corner_radius(Length::px(10.0))
    } else {
        // Of the same kind
        time.padding(Padding::ZERO)
            .background_color(Color::TRANSPARENT)
            .corner_radius(Length::ZERO)
    };
    Item::new(Place::End, time)
}

/// The row of `m`, in which the mouse selects it, replies to it or opens its menu.
pub(super) fn message_row(
    s: &mut AppState,
    chat_id: i64,
    m: &MessageVm,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let (palette, sizes) = (theme.palette, theme.spacing);
    let above = if m.grouped {
        sizes.group_gap
    } else {
        sizes.message_gap
    };
    let beside = if m.avatar_column {
        sizes.message_avatar + sizes.message_avatar_gap
    } else {
        0.0
    };
    let (near, far) = (sizes.message_margin, sizes.message_far_margin);
    let widest = s.chat_width - near - far - beside;
    let chat = &s.settings.theme.chat;
    let selection = chat.selection;
    let (picked, marks) = (s.sliding.check(m, selection), f64::from(s.sliding.marks()));
    let tail = chat.bubble_tails.then_some(match chat.tail_shape {
        TailShape::Corner => Tail::Corner,
        TailShape::Curve => Tail::Curve,
    });
    let floats = pictures::floats(s, m);
    let most = if floats { widest } else { sizes.bubble_width };
    let look = Bubble {
        outgoing: m.outgoing,
        bare: m.bare,
        covered: floats,
        grouped: m.grouped,
        last_in_group: m.last_in_group,
        over_buttons: m.buttons_below,
        tail,
        max_width: widest.min(most).max(80.0),
    };
    let picture = m.avatar_column.then(|| {
        let shown = m.show_avatar.then(|| {
            let photo = m.sender_avatar.as_deref().and_then(|path| s.photo(path));
            let face = Avatar {
                face: Picture::of(photo, m.initials.clone()),
                colors: palette.picture(m.sender_seed),
                dot: None,
            };
            avatar(face, sizes.message_avatar, theme)
        });
        let place = zstack((shown,)).alignment(UnitPoint::LEFT);
        place.dims((Length::px(beside), Dim::MaxContent))
    });
    let covered = pictures::covered(s, m, look);
    let bubble = {
        let theme = theme.in_message(m.has_selected_colors(selection));
        let parts = parts(s, m, &covered.unwrap_or(look), covered.is_some(), theme);
        let bubble = message_bubble(covered.unwrap_or(look), parts, theme);
        if m.time_waits {
            pointed(bubble, m.id).boxed()
        } else {
            bubble.boxed()
        }
    };
    let bubble = if s.settings.theme.chat.beside.share {
        let forward = act(Action::Message(MessageOp::Forward, m.id));
        let share = m.shares.then(|| (Icon::ForwardFilled.path(), forward));
        with_share(bubble, share, &theme).boxed()
    } else {
        bubble
    };
    #[cfg(feature = "bot-keyboards")]
    let (bubble, under) = if m.buttons_below {
        bot_buttons::under_message(bubble, m, &covered.unwrap_or(look), theme)
    } else {
        (bubble, 0.0)
    };
    #[cfg(not(feature = "bot-keyboards"))]
    let under = 0.0;
    let (place, left, right) = if m.outgoing {
        // The user's own messages make room for the marks
        let aside = picked.map_or(0.0, |_| (sizes.check_room - near).max(0.0) * marks);
        (Place::End, far - aside, near + aside)
    } else {
        (Place::Start, near, far)
    };
    let bubble = column(0.0, vec![Item::new(place, bubble)]);
    let row = flex_row((picture, bubble.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::End)
        .gap(Length::ZERO)
        .padding(Padding {
            left: Length::px(left),
            right: Length::px(right),
            top: Length::px(above),
            bottom: Length::px(sizes.message_gap_below),
        })
        .background_color(if m.has_colored_row(selection) {
            palette.selection_overlay
        } else {
            Color::TRANSPARENT
        })
        .width(Dim::Stretch);
    let check = picked.map(|picked| {
        let icon = picked.then(|| Icon::Picked.path());
        let check = check(icon, sizes.message_gap_below + under, marks, &theme);
        check.alignment(UnitPoint::BOTTOM_RIGHT)
    });
    let row = zstack((row, check));
    let message_id = m.id;
    pointer_area(row, move |s: &mut AppState, event| {
        s.dispatch(match event {
            AreaEvent::Press { clicks, ctrl } => Action::MessagePress {
                message_id,
                clicks,
                toggle: ctrl,
            },
            AreaEvent::Drag => Action::MessageDrag(message_id),
            AreaEvent::Release => Action::MessageRelease,
            AreaEvent::Menu(at) => {
                let menu = Menu::Message {
                    chat_id,
                    message_id,
                };
                return s.open_menu(menu, at);
            }
            AreaEvent::Hover(_) | AreaEvent::Button(_) => return,
        });
    })
}

/// `bubble` of this message, which is told apart while the pointer is over it.
fn pointed<V: WidgetView<AppState>>(
    bubble: V,
    message_id: i64,
) -> impl WidgetView<AppState> + use<V> {
    pointer_area(bubble, move |s: &mut AppState, event| match event {
        AreaEvent::Hover(true) => s.pointed = Some(message_id),
        AreaEvent::Hover(false) if s.pointed == Some(message_id) => s.pointed = None,
        // The row hears of the others, too
        _ => {}
    })
    .with_hover()
}

/// The link of `m` that is there once more under its text.
fn link_row<'a>(s: &AppState, m: &'a MessageVm) -> Option<&'a (String, String)> {
    let shown = s.settings.theme.chat.link_row;
    m.bare_link.as_ref().filter(|_| shown)
}

/// Something is under the media of `m`.
fn more_under_media(s: &AppState, m: &MessageVm) -> bool {
    m.has_more_under_media() || link_row(s, m).is_some()
}

/// What is in the bubble with this `look`, its pictures from one edge of it to the other with
/// `to_edges`.
fn parts(
    s: &mut AppState,
    m: &MessageVm,
    look: &Bubble,
    to_edges: bool,
    theme: Theme,
) -> Vec<Part> {
    let (palette, sizes) = (theme.palette, theme.spacing);
    let inline = s.settings.theme.chat.time == Time::Inline && !m.bare;
    let mut end = inline.then(|| time_at_end(&m.time, marks(m.read), theme));
    let link_row = link_row(s, m).cloned();
    let buttons = m.has_buttons_inside();
    let width = look.content_width(&theme);
    let floats = pictures::floats(s, m);
    let mut parts = Vec::new();
    if m.show_sender {
        let face = theme.faces.sender;
        let face = face.in_lines(face.size * sizes.name_line as f32);
        let name = line(&m.sender, face, palette.peer(m.sender_seed));
        parts.push(Item::new(Place::Start, name));
    }
    if floats {
        parts.push(pictures::floating(s, m, look.max_width, theme));
    } else if let Some(from) = &m.forwarded {
        let color = service_color(m.outgoing, &theme);
        let from = line(from, small(sizes.quote_text).bold(), color);
        parts.push(Item::new(Place::Start, from));
    }
    if let Some(reply) = m.reply.as_ref().filter(|_| !floats) {
        parts.push(reply_quote(s, m, reply, theme));
    }
    let others = [!parts.is_empty(), more_under_media(s, m)];
    parts.extend(files::files(s, m, look, others, &mut end, theme));
    // Only the text makes a bubble wider than the pictures in it
    let mut wide = Vec::new();
    if to_edges {
        let last = !more_under_media(s, m);
        let edges = [parts.is_empty(), last];
        wide.push(parts.len());
        parts.push(pictures::pictures(s, m, look, edges, theme));
        if last {
            // The time is on them
            return narrowed(parts, &wide);
        }
    } else if !m.album.is_empty() {
        parts.push(album(s, &m.album, width, theme));
    } else if let Some(shown) = m
        .media
        .as_ref()
        .filter(|shown| !floats && shown.file.is_none())
    {
        media(s, m.id, shown, width, theme, &mut parts);
    }
    if !m.bare {
        let is_last =
            m.link_card.is_none() && link_row.is_none() && m.reactions.is_empty() && !buttons;
        if !m.text.text.is_empty() {
            wide.push(parts.len());
        }
        parts.extend(words(s, m, is_last, &mut end, theme));
    }
    if let Some(card) = &m.link_card {
        parts.push(link_card(s, m, card, width, theme));
    }
    if let Some((url, shown)) = link_row {
        let face = small(theme.typography.small.into());
        let link = flex_row((
            svg_icon(Icon::Link.path(), palette.accent_text, 13.0),
            line(&shown, face, palette.accent_text),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0));
        let link = pressable(link, Fill::NONE, Some(opens(url)));
        parts.push(Item::new(Place::Start, link));
    }
    if !m.reactions.is_empty() {
        let end = if buttons { None } else { end.take() };
        parts.push(reactions(s, m, end, theme));
    }
    #[cfg(feature = "bot-keyboards")]
    if buttons {
        parts.push(keyboard(m, theme));
    }
    if let Some(end) = end {
        parts.push(end.alone(0.0));
    } else if !inline && !floats {
        parts.push(meta(m, theme));
    }
    if to_edges {
        narrowed(parts, &wide)
    } else {
        parts
    }
}

/// The text of `m` and what is quoted in it. If that `is_last` in its bubble, the text ends with
/// `end`.
fn words(
    s: &AppState,
    m: &MessageVm,
    is_last: bool,
    end: &mut Option<End<AppState>>,
    theme: Theme,
) -> Vec<Part> {
    let mut parts = Vec::new();
    if !m.text.text.is_empty() {
        let ends = is_last && m.code_blocks.is_empty() && m.blockquotes.is_empty();
        let end = if ends { end.take() } else { None };
        // The time is at the right of the bubble
        let place = if end.is_some() {
            Place::Whole
        } else {
            Place::Start
        };
        parts.push(Item::new(place, body(s, m, end, theme)));
    }
    let blocks = m.code_blocks.iter();
    parts.extend(blocks.map(|code| code_block(m.id, code, theme)));
    let quotes = m.blockquotes.iter();
    parts.extend(quotes.map(|quoted| quote_card(s, m, quoted, theme)));
    parts
}

/// `parts` where only the `wide` ones make their bubble wider.
fn narrowed(parts: Vec<Part>, wide: &[usize]) -> Vec<Part> {
    let parts = parts.into_iter().enumerate();
    let parts = parts.map(|(at, part)| part.narrowed(!wide.contains(&at)));
    parts.collect()
}

/// What `media` is seen as in a box of this `size`: all of it, or it `covers` the box.
fn media_picture(
    s: &mut AppState,
    media: &MediaVm,
    size: (f32, f32),
    covers: bool,
) -> Option<Shown> {
    let still = small_picture(s, media);
    let moving = media.moving.as_deref();
    s.moving(still, moving, media.pixels, size, covers, Spot::Chat)
}

/// The small picture that is there before `media` is.
fn small_picture(s: &mut AppState, media: &MediaVm) -> Option<ImageBrush> {
    match (&media.image, &media.minithumbnail) {
        (Some(path), _) => s.image(path),
        (None, Some(base64)) => s.preview(base64),
        (None, None) => None,
    }
}

/// Pictures, at most `width` wide together.
fn album(s: &mut AppState, tiles: &[AlbumTileVm], width: f64, theme: Theme) -> Part {
    let palette = theme.palette;
    let places = pictures::album_places(s, tiles, width, album::GAP);
    let shown = tiles.iter().zip(&places.tiles).map(|(tile, at)| {
        let space = (at.width, at.height);
        let picture = match media_picture(s, &tile.media, space, true) {
            Some(picture) => {
                let picture = photo_under(theme.over_pictures(), picture, [CORNER; 4]);
                let button = pictures::stop_button(&tile.media);
                zstack((picture, button.map(|button| button.view(theme)))).boxed()
            }
            None => {
                let face = small(theme.typography.small.into());
                let kind = line(tile.media.kind.label(), face, palette.text_secondary);
                zstack((kind,))
                    .background_color(palette.surface_elevated)
                    .corner_radius(Length::px(CORNER))
                    .boxed()
            }
        };
        let open = Action::MediaPress(tile.message_id);
        let size = [at.width, at.height].map(f64::from);
        let shown = pressable(sized(picture, size), Fill::NONE, Some(act(open)));
        (pictures::place_of(at), shown.boxed())
    });
    let shown = shown.collect::<Vec<_>>();
    let (wide, high) = places.size;
    Item::new(
        Place::Start,
        placed(Size::new(wide.into(), high.into()), shown),
    )
}

/// What a message shows besides its text, at most `width` wide: a picture, or the name of a file.
fn media(
    s: &mut AppState,
    message_id: i64,
    media: &MediaVm,
    width: f64,
    theme: Theme,
    parts: &mut Vec<Part>,
) {
    let palette = theme.palette;
    let open = Action::MediaPress(message_id);
    if let Some(picture) = media_picture(s, media, media.size, false) {
        let (wide, high) = media.size;
        let scale = (width / f64::from(wide.max(1.0))).min(1.0);
        let size = [wide, high].map(|side| f64::from(side) * scale);
        let radius = if media.is_sticker {
            0.0
        } else {
            theme.spacing.radius
        };
        // A color over a sticker would be over the holes in it, too
        let over = if media.is_sticker {
            Color::TRANSPARENT
        } else {
            theme.over_pictures()
        };
        let button = pictures::stop_button(media).map(|button| button.view(theme));
        let picture = contained_under(over, picture, [radius; 4]);
        let picture = sized(zstack((picture, button)), size);
        let open = media.opens_externally.then(|| act(open.clone()));
        let picture = pressable(picture, Fill::NONE, open);
        parts.push(Item::new(Place::Start, picture));
    }
    if let Some(name) = &media.file_label {
        let face = small(theme.typography.small.into());
        let file = flex_row((
            line(name, face, palette.text_primary).flex(1.0),
            line(media.press(), face.bold(), palette.accent_text),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(8.0));
        let file = button(file, act(open)).with_class("file");
        parts.push(Item::new(Place::Whole, keep_clicks(file)));
    }
}

/// The text of `m`, and what it ends with.
fn body(
    s: &AppState,
    m: &MessageVm,
    end: Option<End<AppState>>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let chat = &s.settings.theme.chat;
    let runs = m.text.runs.iter().map(|run| {
        let style = run.style;
        StyledRun {
            range: run.range.clone(),
            bold: style.bold,
            italic: style.italic,
            underline: style.underline,
            strikethrough: style.strikethrough,
            dim: style.dim,
            code: style.code,
            link: style.link,
            mention: style.mention,
            hidden: style.spoiler && !m.spoiler_revealed,
            ..StyledRun::default()
        }
    });
    let content = MessageText {
        text: m.text.text.as_str().into(),
        runs: runs.collect(),
        selection: m.text_selection.clone(),
    };
    let look = Look {
        plain_links: chat.links == Links::Plain,
        dust: chat.spoilers == Spoilers::Dust,
        fit: chat.fit_text,
        ..Look::of_message(m.outgoing, &theme)
    };
    let message_id = m.id;
    let events = move |s: &mut AppState, event| {
        s.dispatch(match event {
            TextEvent::Press { at, clicks } => Action::TextPress {
                message_id,
                at,
                clicks,
            },
            TextEvent::Drag { at } => Action::TextDrag { at },
            TextEvent::Release => Action::TextRelease,
        });
    };
    message_text(content, look, events).ends_with(end)
}

/// The reactions to `m`, and what the last row of them ends with.
fn reactions(s: &AppState, m: &MessageVm, end: Option<End<AppState>>, theme: Theme) -> Part {
    let sizes = theme.spacing;
    let pills = s.settings.theme.chat.reactions == Reactions::Pills;
    let shown = m.reactions.iter().map(|vm| {
        let reaction = Reaction {
            icon: vm.custom.then(|| Icon::Star.path()),
            emoji: vm.emoji.clone(),
            count: vm.count,
            chosen: vm.chosen,
            outgoing: m.outgoing,
        };
        let react = act(Action::Message(MessageOp::React(vm.emoji.clone()), m.id));
        if pills {
            Item::new(Place::Start, pill(&reaction, theme, react))
        } else {
            Item::new(Place::Start, chip(&reaction, theme, react))
        }
    });
    let gap = sizes.reaction_gap;
    let end = end.map(|end| {
        let beside = end.gap - gap;
        end.alone(beside)
    });
    let around = Insets::new(-sizes.reaction_inset, sizes.reaction_margin, 0.0, 0.0);
    Item::new(Place::Whole, rows(gap, shown.chain(end).collect())).around(around)
}

/// The quotes have the color of who they are of.
fn behind_quotes(s: &AppState) -> Behind {
    match s.settings.theme.chat.quotes {
        Quotes::Plain => Behind::Plain,
        Quotes::Colored => Behind::Bar,
    }
}

/// What `m` is a reply to.
fn reply_quote(s: &AppState, m: &MessageVm, reply: &ReplyVm, theme: Theme) -> Part {
    let who = reply.sender_seed.map(|seed| theme.palette.peer(seed));
    let (own_bar, own) = (
        reply_bar(m.outgoing, &theme),
        service_color(m.outgoing, &theme),
    );
    let floats = pictures::floats(s, m);
    let behind = if floats {
        Behind::Panel
    } else {
        behind_quotes(s)
    };
    let colored = behind == Behind::Bar;
    let (bar, sender) = match who {
        _ if floats => (theme.palette.service_color, theme.palette.service_color),
        // In a message of the user's own everything is a shade of its color
        _ if colored && m.outgoing => (own_bar, own),
        Some(who) if colored => (who, who),
        _ => (own_bar, who.unwrap_or(own)),
    };
    let sizes = theme.spacing;
    let face = small(sizes.quote_text);
    let color = if floats {
        sender
    } else {
        theme.palette.quote_color
    };
    let words = [
        line(&reply.sender, face.bold(), sender).boxed(),
        line(&reply.text, face, color).boxed(),
    ];
    let words = words.map(|words| Item::new(Place::Start, words));
    let words = column(sizes.quote_line_gap, words.into());
    let from = Some(m.id);
    let jump = reply.target;
    let jump = jump.map(|message_id| act(Action::JumpTo { message_id, from }));
    quote(words, bar, behind, theme, jump)
}

/// A quote in the text of `m`, which can be long.
fn quote_card(s: &AppState, m: &MessageVm, vm: &BlockquoteVm, theme: Theme) -> Part {
    let (message_id, index) = (m.id, vm.index);
    let face = small(theme.spacing.quote_text);
    let mut words = vec![paragraph(&vm.text, face, theme.palette.quote_color, &theme)];
    if let Some(toggle) = vm.toggle_label {
        let color = service_color(m.outgoing, &theme);
        words.push(Item::new(Place::Start, line(toggle, face.bold(), color)));
    }
    let toggle = Action::ToggleBlockquote { message_id, index };
    let bar = reply_bar(m.outgoing, &theme);
    quote(
        column(3.0, words),
        bar,
        behind_quotes(s),
        theme,
        Some(act(toggle)),
    )
}

/// The preview of a link of `m` in a text at most `width` wide.
fn link_card(s: &mut AppState, m: &MessageVm, card: &LinkCardVm, width: f64, theme: Theme) -> Part {
    let (palette, sizes) = (theme.palette, theme.spacing);
    let face = small(sizes.quote_text);
    let words = [
        (
            &card.site_name,
            face.bold(),
            service_color(m.outgoing, &theme),
        ),
        (&card.title, face.bold(), palette.text_primary),
        (&card.description, face, palette.quote_color),
    ];
    let words = words.into_iter().filter(|(words, ..)| !words.is_empty());
    let words = words.map(|(words, face, color)| paragraph(words, face, color, &theme));
    let words = column(1.0, words.collect());
    let picture = card.thumbnail.as_deref().and_then(|path| s.image(path));
    let picture = picture.map(|picture| {
        let size = if card.large {
            let beside = sizes.quote_bar + sizes.quote_left + sizes.quote_right;
            [
                (width - beside).max(1.0),
                LARGE_THUMBNAIL.min((width - beside).max(1.0) * 0.55),
            ]
        } else {
            [SMALL_THUMBNAIL; 2]
        };
        let over = theme.over_pictures();
        sized(photo_under(over, picture.into(), [CORNER; 4]), size)
    });
    let content: Any = if card.large {
        let picture = picture.map(|picture| Item::new(Place::Start, picture));
        let parts = std::iter::once(Item::new(Place::Start, words)).chain(picture);
        column(4.0, parts.collect()).boxed()
    } else {
        flex_row((words.flex(1.0), picture))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::px(8.0))
            .boxed()
    };
    let bar = reply_bar(m.outgoing, &theme);
    let open = opens(card.url.clone());
    quote(content, bar, behind_quotes(s), theme, Some(open))
}

/// Code in its own box, which can be copied.
fn code_block(message_id: i64, block: &CodeBlockVm, theme: Theme) -> Part {
    let palette = theme.palette;
    let index = block.index;
    let copy = act(Action::CopyCodeBlock { message_id, index });
    let copy = text_button(block.copy_label.to_owned(), false, theme, copy);
    let title = small(theme.typography.small.into()).bold();
    let header = flex_row((
        line(&block.header, title, palette.accent_text).flex(1.0),
        keep_clicks(copy),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(8.0));
    let header = sized_box(header)
        .padding(sides([8.0, 4.0]))
        .background_color(palette.surface_elevated);

    let mut text = String::with_capacity(block.code.len());
    let mut runs = Vec::new();
    let lines = split_spans_by_line(&block.code, &block.tokens);
    for (at, tokens) in lines.into_iter().enumerate() {
        if at > 0 {
            text.push('\n');
        }
        for (words, kind) in tokens {
            let start = text.len();
            text.push_str(words);
            runs.push(StyledRun {
                range: start..text.len(),
                color: Some(syntax_color(kind, &theme)),
                ..StyledRun::default()
            });
        }
    }
    let face = theme.faces.code;
    let look = Look::new(
        face.in_lines(face.size * LINE),
        palette.text_primary,
        &theme,
    );
    let code = sized_box(still_text(text, runs, look)).padding(sides([8.0, 6.0]));
    let parts = vec![
        Item::new(Place::Whole, header),
        Item::new(Place::Start, code),
    ];
    let block = sized_box(column(0.0, parts))
        .background_color(palette.surface)
        .border(palette.border, Length::px(1.0))
        .corner_radius(Length::px(CORNER));
    Item::new(Place::Whole, block).around(Insets::new(0.0, 3.0, 0.0, 0.0))
}

/// The buttons a bot put under its message.
#[cfg(feature = "bot-keyboards")]
fn keyboard(m: &MessageVm, theme: Theme) -> Part {
    use tgrs_xilem_ui::atoms::button;

    let message_id = m.id;
    let rows = m.inline_keyboard.iter().map(|buttons| {
        let buttons = buttons.iter().map(|button| {
            let press = act(Action::PressInlineButton {
                message_id,
                action: button.action.clone(),
            });
            keep_clicks(button::chip(button.text.clone(), false, theme, press))
        });
        let row = flex_row(buttons.collect::<Vec<_>>()).gap(Length::px(4.0));
        Item::new(Place::Start, row)
    });
    Item::new(Place::Start, column(4.0, rows.collect()))
}
