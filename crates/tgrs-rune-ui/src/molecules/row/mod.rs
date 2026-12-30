//! Rows of a list.

use std::ops::Range;

use rune::{Color, Cursor, El, Span, col, el, rich, row};

use crate::{
    atoms::{
        avatar::{Avatar, avatar},
        button::pressable,
        label::{line, strong_line, text},
        message_time::Marks,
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

/// The last message in one line, after what is before it.
fn last_message(chat: &ChatRow<'_>, colors: &Colors) -> El {
    let (lead, words) = (chat.lead, chat.snippet);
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
    under = under.child(last_message(chat, &colors).grow(1.0));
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
    let line = match chat.avatar {
        Some(face) if chat.selected => {
            let face = Avatar {
                dot: face.dot.map(|_| [P::active_online(), P::active_ring()]),
                ..face
            };
            line.child(avatar(face, Size::chat_avatar()))
        }
        Some(face) => line.child(avatar(face, Size::chat_avatar())),
        None => line,
    };
    let line = pressable(line)
        .label(chat.title)
        .a11y_selected(chat.selected)
        .fill(bg)
        .hover_fill(hovered);
    style.on(line).child(words)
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
        .radius(Size::radius())
        .child(first);
    if !secondary.is_empty() {
        lines = lines.child(line(secondary, Size::small(), P::text_secondary()));
    }
    if clickable {
        pressable(lines)
            .label(primary)
            .hover_fill(P::surface_hover())
    } else {
        lines.cursor(Cursor::Default)
    }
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
