//! Rows of a list.

use std::{borrow::Cow, ops::Range};

use rune::{Color, Cursor, El, Pixels, Span, col, el, rich, row};

use crate::{
    atoms::{
        avatar::{Avatar, avatar},
        button::pressable,
        label::{line, strong_line, text},
        message_time::Marks,
        picture::cover,
        ripple::ripple,
        tag::{badge, unread_colors},
    },
    icons::icon,
    tokens::{Control, NightPalette as P, Size, Typeface},
};

/// Height of a [`chat_row`].
pub fn chat_row_height() -> f32 {
    let padding = Control::ChatRow.style().padding;
    46.0 + 2.0 * padding.map_or_else(Size::sm, |[_, y]| y)
}

/// How much larger than a small picture the icon of a file is.
const SIGN_ICON: f32 = 2.0;
/// Before and after a small picture, and an icon.
const SIGN_GAPS: [[f32; 2]; 2] = [[5.0, 5.0], [3.0, 3.0]];
/// Between small pictures.
const SIGN_GAP: f32 = 2.0;
/// How round the corners of a small picture are.
const SIGN_RADIUS: f32 = 2.0;

/// What stands for a picture or a file before the last message.
#[derive(Clone)]
pub enum Sign<'a> {
    /// Small pictures, one after another.
    Pictures(Vec<SmallPicture<'a>>),
    /// The SVG of an icon.
    Icon(&'static str),
}

/// A small picture.
#[derive(Clone)]
pub struct SmallPicture<'a> {
    /// It.
    pub pixels: &'a Pixels,
    /// It is round.
    pub is_round: bool,
    /// The SVG on it, if it is of a video.
    pub play: Option<&'static str>,
}

/// A chat or a forum's topic in a list.
#[derive(Clone, Default)]
pub struct ChatRow<'a> {
    /// Its picture, if they are shown.
    pub avatar: Option<Avatar<'a>>,
    /// Its name.
    pub title: &'a str,
    /// The SVG before its name, for what kind of chat it is.
    pub kind: Option<&'static str>,
    /// The check marks before the time.
    pub marks: Option<Marks<'a>>,
    /// The time of the last message.
    pub time: &'a str,
    /// What is before the last message in a color of its own; may be empty.
    pub lead: &'a str,
    /// Who wrote it, in the same color before the `sign`; may be empty.
    pub author: &'a str,
    /// What stands for a picture or a file in it.
    pub sign: Option<Sign<'a>>,
    /// The last message.
    pub snippet: &'a str,
    /// The parts of it that have the color of the name.
    pub bright: &'a [Range<usize>],
    /// The word before a draft.
    pub draft: Option<&'a str>,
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
struct Colors {
    name: fn() -> Color,
    date: fn() -> Color,
    sent: fn() -> Color,
    lead: fn() -> Color,
    text: fn() -> Color,
    draft: fn() -> Color,
    icon: fn() -> Color,
}

const USUAL: Colors = Colors {
    name: P::text_primary,
    date: P::text_date,
    sent: P::chat_sent,
    lead: P::chat_author,
    text: P::text_secondary,
    draft: P::draft,
    icon: P::chat_pin,
};

/// Those of the open one.
const ACTIVE: Colors = Colors {
    name: P::active_name,
    date: P::active_date,
    sent: P::active_sent,
    lead: P::active_text,
    text: P::active_text,
    draft: P::active_draft,
    icon: P::active_pin,
};

/// The `author` and what stands for the media, before the last message.
fn sign(author: &str, sign: &Sign<'_>, colors: &Colors) -> El {
    let size = Size::chat_sign();
    let [picture, file] = SIGN_GAPS;
    let (shown, [before, after]) = match sign {
        Sign::Pictures(pictures) => {
            let shown = pictures.iter().map(|it| {
                let radius = if it.is_round { size / 2.0 } else { SIGN_RADIUS };
                let play = it.play;
                let play = play.map(|path| icon(path, size / 2.0, P::picture_time()));
                cover(it.pixels, size, size, radius).center().children(play)
            });
            (row().gap(SIGN_GAP).children(shown), picture)
        }
        Sign::Icon(path) => (icon(path, size + SIGN_ICON, (colors.lead)()), file),
    };
    let author = (!author.is_empty())
        .then(|| line(author, Typeface::chat_preview(), (colors.lead)()).mr(before));
    let shown = shown.shrink_by(0.0).mr(after);
    row().items_center().children(author).child(shown)
}

/// The last message in one line, after what is before it.
fn last_message(chat: &ChatRow<'_>, colors: &Colors) -> El {
    // The author is before the sign, or here if that can't be drawn
    let lead = match (&chat.sign, chat.author) {
        (Some(_), _) | (_, "") => Cow::Borrowed(chat.lead),
        (None, author) => format!("{author} {}", chat.lead)
            .trim_end()
            .to_owned()
            .into(),
    };
    let words = chat.snippet;
    if lead.is_empty() && chat.bright.is_empty() {
        return line(words, Typeface::chat_preview(), (colors.text)());
    }
    let span = |part: Range<usize>, color| {
        let mut span = Span::new(part.start, part.end);
        span.color = Some(color);
        span
    };
    let (words, before) = if lead.is_empty() {
        (words.to_owned(), 0)
    } else {
        (format!("{lead} {words}"), lead.len() + 1)
    };
    let bright = chat.bright.iter();
    let bright = bright.map(|part| {
        let part = part.start + before..part.end + before;
        span(part, (colors.name)())
    });
    let lead = (!lead.is_empty()).then(|| span(0..lead.len(), (colors.lead)()));
    rich(words, lead.into_iter().chain(bright).collect())
        .font(Typeface::chat_preview())
        .color((colors.text)())
        .truncate()
}

/// A row for `chat`, as wide as there is space.
pub fn chat_row(chat: &ChatRow<'_>) -> El {
    let (bg, hovered) = if chat.selected {
        (P::surface_selected(), P::surface_selected_hover())
    } else {
        (P::surface(), P::surface_hover())
    };
    let colors = if chat.selected { ACTIVE } else { USUAL };
    let style = Control::ChatRow.style_unless(chat.selected);
    let name = style.foreground.unwrap_or_else(colors.name);
    let name_line = line(chat.title, Typeface::chat_name(), name).grow(1.0);
    let mut when = row().items_center().gap(Size::chat_mark_gap());
    if let Some(marks) = chat.marks {
        let size = Size::chat_mark();
        let room = if marks.two {
            Size::chat_read_room()
        } else {
            Size::chat_sent_room()
        };
        when = when.child(icon(marks.path, size, (colors.sent)()).mr(room - size));
    }
    let when = when.child(text(chat.time, Typeface::time(), (colors.date)()));
    let top = row().items_center().gap(4.0).h(20.0);
    let kind = chat.kind.map(|path| icon(path, Size::chat_kind(), name));
    let title = row().grow(1.0).shrink().items_center().gap(3.0);
    let title = title.children(kind).child(name_line);
    let top = top.child(title).child(when);
    let mut under = row().items_center().gap(6.0).h(20.0);
    if let Some(draft) = chat.draft {
        under = under.child(text(draft, Typeface::chat_preview(), (colors.draft)()));
    }
    let message = last_message(chat, &colors).grow(1.0);
    under = under.child(match &chat.sign {
        Some(shown) => {
            let shown = sign(chat.author, shown, &colors);
            row()
                .grow(1.0)
                .shrink()
                .items_center()
                .child(shown)
                .child(message)
        }
        None => message,
    });
    if chat.mentioned {
        under = under.child(badge("@", P::badge_unread(), P::on_accent()));
    }
    if chat.unread > 0 {
        let (bg, fg) = unread_colors(chat.selected, chat.muted);
        under = under.child(badge(chat.unread.to_string(), bg, fg));
    } else if let Some(path) = chat.icon {
        under = under.child(icon(path, Size::chat_pin_size(), (colors.icon)()));
    }
    let words = col()
        .grow(1.0)
        .shrink()
        .gap(Size::chat_line_gap())
        .child(top)
        .child(under);
    let line = row()
        .w_full()
        .h(chat_row_height())
        .px(10.0)
        .gap(Size::chat_gap())
        .items_center();
    let face = chat.avatar.map(|face| {
        let dot = if chat.selected {
            face.dot.map(|_| [P::active_online(), P::active_ring()])
        } else {
            face.dot
        };
        avatar(Avatar { dot, ..face }, Size::chat_avatar())
    });
    let line = pressable(line)
        .label(chat.title)
        .a11y_selected(chat.selected)
        .fill(bg)
        .hover_fill(hovered);
    let wave = if chat.selected {
        P::active_ripple()
    } else {
        P::chat_ripple()
    };
    let line = ripple(style.on(line), wave, style.radius.unwrap_or(0.0));
    line.children(face).child(words)
}

/// `primary` over `secondary` (left out when empty), after the SVG at `path`; `clickable`
/// adds the hover and the pointer.
pub fn two_line_row(
    path: Option<&'static str>,
    primary: &str,
    secondary: &str,
    clickable: bool,
) -> El {
    let mut first = row().items_center().gap(8.0);
    if let Some(path) = path {
        first = first.child(icon(path, 16.0, P::text_secondary()));
    }
    first = first.child(line(primary, Size::body(), P::text_primary()));
    let mut lines = col()
        .shrink()
        .px(12.0)
        .py(8.0)
        .gap(2.0)
        .radius(Size::radius());
    if clickable {
        let pressed = pressable(lines)
            .label(primary)
            .hover_fill(P::surface_hover());
        lines = ripple(pressed, P::ripple(), Size::radius());
    } else {
        lines = lines.cursor(Cursor::Default);
    }
    lines = lines.child(first);
    if !secondary.is_empty() {
        lines = lines.child(line(secondary, Size::small(), P::text_secondary()));
    }
    lines
}

/// A person: the avatar, the name over the status, and what they are in the group.
pub fn person_row(face: Avatar<'_>, name: &str, status: &str, role: Option<&str>) -> El {
    let color = if face.dot.is_some() {
        P::accent_text()
    } else {
        P::text_secondary()
    };
    let mut words =
        col()
            .grow(1.0)
            .shrink()
            .child(strong_line(name, Size::small(), P::text_primary()));
    if !status.is_empty() {
        words = words.child(line(status, Size::small(), color));
    }
    let person = row()
        .w_full()
        .items_center()
        .gap(10.0)
        .child(avatar(face, 34.0))
        .child(words);
    match role {
        Some(role) => person.child(text(role, Size::small(), P::accent_text())),
        None => person.child(el()),
    }
}
