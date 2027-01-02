//! A chat or a forum's topic in a list.

use std::ops::Range;

use xilem::{
    AnyWidgetView, Color, ImageBrush, WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{FlexExt, flex_col, flex_row, sized_box, zstack},
};

use crate::{
    atoms::{
        avatar::{Avatar, avatar},
        badge::{badge, unread_colors},
        line::{Part, line, line_of},
        message_time::{Marks, check_marks},
        picture::photo,
        push_button::button,
    },
    classes::ClassExt,
    icons::svg_icon,
    tokens::{Control, Palette, Theme},
};

#[cfg(test)]
mod tests;

/// Height of a [`chat_row`].
pub fn chat_row_height(theme: &Theme) -> f64 {
    let padding = theme.controls.get(Control::ChatRow).padding;
    46.0 + padding.map_or(theme.spacing.sm, |[_, y]| y) * 2.0
}

/// How much larger than a small picture the icon of a file is.
const SIGN_ICON: f64 = 2.0;
/// Before and after a small picture, and an icon.
const SIGN_GAPS: [[f64; 2]; 2] = [[5.0; 2], [3.0; 2]];
/// Between small pictures.
const SIGN_GAP: f64 = 2.0;
/// How round the corners of a small picture are.
const SIGN_RADIUS: f64 = 2.0;

/// What stands for a picture or a file before the last message.
#[derive(Debug, Clone)]
pub enum Sign {
    /// Small pictures, one after another.
    Pictures(Vec<SmallPicture>),
    /// The SVG of an icon.
    Icon(&'static str),
}

/// A small picture.
#[derive(Debug, Clone)]
pub struct SmallPicture {
    /// It.
    pub image: ImageBrush,
    /// It is round.
    pub is_round: bool,
    /// The SVG on it, if it is of a video.
    pub play: Option<&'static str>,
}

/// A chat or a forum's topic in a list.
#[derive(Debug, Clone, Default)]
pub struct ChatRow {
    /// Its picture, if they are shown.
    pub avatar: Option<Avatar>,
    /// Its name.
    pub title: String,
    /// The SVG before its name, for what kind of chat it is.
    pub kind: Option<&'static str>,
    /// The check marks before the time.
    pub marks: Option<Marks>,
    /// The time of the last message.
    pub time: String,
    /// What is before the last message in a color of its own; may be empty.
    pub lead: String,
    /// Who wrote it, in the same color before the `sign`; may be empty.
    pub author: String,
    /// What stands for a picture or a file in it.
    pub sign: Option<Sign>,
    /// The last message.
    pub snippet: String,
    /// The parts of it that have the color of the name.
    pub bright: Vec<Range<usize>>,
    /// The word before a draft.
    pub draft: Option<String>,
    /// Someone mentioned the user.
    pub mentioned: bool,
    /// How many messages are unread.
    pub unread: i32,
    /// It makes no sound.
    pub muted: bool,
    /// The SVG shown in the place of the count when all is read.
    pub icon: Option<&'static str>,
    /// It is open.
    pub selected: bool,
}

/// The colors of what is on a [`chat_row`].
#[derive(Debug, Clone, Copy, PartialEq)]
struct Colors {
    name: Color,
    date: Color,
    sent: Color,
    lead: Color,
    text: Color,
    draft: Color,
    icon: Color,
}

impl Colors {
    fn new(p: &Palette, selected: bool) -> Self {
        if selected {
            return Self {
                name: p.active_name,
                date: p.active_date,
                sent: p.active_sent,
                lead: p.active_text,
                text: p.active_text,
                draft: p.active_draft,
                icon: p.active_pin,
            };
        }
        Self {
            name: p.text_primary,
            date: p.text_date,
            sent: p.chat_sent,
            lead: p.chat_author,
            text: p.text_secondary,
            draft: p.draft,
            icon: p.chat_pin,
        }
    }
}

/// The `author` and what stands for the media, before the last message.
fn sign<State: 'static>(
    author: &str,
    sign: Sign,
    colors: &Colors,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let size = theme.spacing.chat_sign;
    let [picture, file] = SIGN_GAPS;
    let (shown, [wide, high], [before, after]) = match sign {
        Sign::Pictures(pictures) => {
            let count = pictures.len() as f64;
            let shown = pictures.into_iter().map(|it| {
                let radius = if it.is_round { size / 2.0 } else { SIGN_RADIUS };
                let color = theme.palette.picture_time;
                let play = it.play.map(|path| svg_icon(path, color, size / 2.0));
                let shown = zstack((photo(it.image, [radius; 4]), play));
                let shown = sized_box(shown.alignment(UnitPoint::CENTER));
                shown.dims((Length::px(size), Length::px(size)))
            });
            let shown = flex_row(shown.collect::<Vec<_>>()).gap(Length::px(SIGN_GAP));
            let wide = count * (size + SIGN_GAP) - SIGN_GAP;
            (shown.boxed(), [wide, size], picture)
        }
        Sign::Icon(path) => {
            let size = size + SIGN_ICON;
            (svg_icon(path, colors.lead, size).boxed(), [size; 2], file)
        }
    };
    let shown = sized_box(shown).dims((Length::px(wide), Length::px(high)));
    let shown = sized_box(shown).padding(Padding {
        right: Length::px(after),
        ..Padding::ZERO
    });
    let face = theme.faces.chat_preview;
    let author = (!author.is_empty()).then(|| line(author, face, colors.lead));
    flex_row((author, shown))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(before))
        .width(Dim::MaxContent)
}

/// The last message in one line, after what is before it.
fn last_message(chat: &ChatRow, colors: &Colors) -> Vec<Part> {
    let mut parts = Vec::new();
    // The author is before the sign, or here if that can't be drawn
    let author = chat.sign.is_none().then_some(&chat.author);
    for lead in author.into_iter().chain([&chat.lead]) {
        if !lead.is_empty() {
            parts.push(Part::new(format!("{lead} "), colors.lead));
        }
    }
    let words = &chat.snippet;
    let mut from = 0;
    for bright in &chat.bright {
        parts.push(Part::new(&words[from..bright.start], colors.text));
        parts.push(Part::new(&words[bright.clone()], colors.name));
        from = bright.end;
    }
    parts.push(Part::new(&words[from..], colors.text));
    parts
}

/// A row for `chat`, as wide as there is space; a press on it does `on_select`.
pub fn chat_row<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    chat: ChatRow,
    theme: Theme,
    on_select: F,
) -> impl WidgetView<State> + use<State, F> {
    let (sizes, faces) = (theme.spacing, theme.faces);
    let colors = Colors::new(&theme.palette, chat.selected);
    let own = theme.controls.get(Control::ChatRow).foreground;
    let name = own.filter(|_| !chat.selected).unwrap_or(colors.name);

    // The texts are as high as this, whatever is beside them
    let high = |line: Box<AnyWidgetView<State>>| line.dims((Dim::Stretch, Length::px(20.0)));
    let marks = chat.marks.map(|marks| {
        let room = [sizes.chat_sent_room, sizes.chat_read_room];
        check_marks(marks, colors.sent, sizes.chat_mark, room)
    });
    let when = flex_row((marks, line(&chat.time, faces.time, colors.date)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(sizes.chat_mark_gap))
        .width(Dim::MaxContent);
    let kind = chat.kind.map(|path| svg_icon(path, name, sizes.chat_kind));
    let title = flex_row((kind, line(&chat.title, faces.chat_name, name).flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(3.0));
    let top = flex_row((title.flex(1.0), when))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0));

    let draft = chat.draft.as_deref();
    let draft = draft.map(|draft| line(draft, faces.chat_preview, colors.draft));
    let mention = chat.mentioned.then(|| {
        let colors = (theme.palette.badge_unread, theme.palette.accent_fg);
        badge("@".to_owned(), colors, theme)
    });
    let count = (chat.unread > 0).then(|| {
        let colors = unread_colors(chat.selected, chat.muted, theme);
        badge(chat.unread.to_string(), colors, theme)
    });
    let icon = chat.icon.filter(|_| chat.unread <= 0);
    let icon = icon.map(|path| svg_icon(path, colors.icon, sizes.chat_pin_size));
    let message = line_of(last_message(&chat, &colors), faces.chat_preview);
    let shown = chat
        .sign
        .map(|shown| sign(&chat.author, shown, &colors, theme));
    let message = flex_row((shown, message.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::ZERO);
    let under = flex_row((draft, message.flex(1.0), mention, count, icon))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(6.0));

    let picture = chat.avatar.map(|face| {
        let dot = |dot: [Color; 2]| {
            if chat.selected {
                [theme.palette.active_online, theme.palette.active_ring]
            } else {
                dot
            }
        };
        let face = Avatar {
            dot: face.dot.map(dot),
            ..face
        };
        avatar(face, sizes.chat_avatar, theme)
    });
    let texts = flex_col((high(top.boxed()), high(under.boxed())))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(sizes.chat_line_gap))
        // Only as high as they are, to be in the middle
        .height(Dim::MaxContent);
    let inside = flex_row((picture, texts.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(sizes.chat_gap))
        .width(Dim::Stretch);
    let class = if chat.selected {
        "chat-row-selected"
    } else {
        "chat-row"
    };
    let height = Length::px(chat_row_height(&theme));
    sized_box(button(inside, on_select).with_class(class)).dims((Dim::Stretch, height))
}
