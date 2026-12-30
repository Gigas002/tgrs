//! Rows of a list.

use rune::{Cursor, El, col, el, row};

use crate::{
    atoms::{
        avatar::{Avatar, avatar},
        button::pressable,
        label::{line, strong_line, text},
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
    /// The read-receipt SVG drawn before the time.
    pub read_icon: Option<&'static str>,
    /// The time of the last message.
    pub time: &'a str,
    /// The last message.
    pub snippet: &'a str,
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

/// A row for `chat`, as wide as there is space.
pub fn chat_row(chat: &ChatRow<'_>) -> El {
    let (bg, hovered) = if chat.selected {
        (P::surface_selected(), P::surface_selected_hover())
    } else {
        (P::surface(), P::surface_hover())
    };
    let (meta, snippet) = if chat.selected {
        (P::meta_out(), P::text_primary())
    } else {
        (P::text_secondary(), P::text_secondary())
    };
    let style = Control::ChatRow.style_unless(chat.selected);
    let name = style.foreground.unwrap_or_else(P::text_primary);
    let title = line(chat.title, Typeface::chat_name(), name).grow(1.0);
    let date = if chat.selected { meta } else { P::text_date() };
    let mut when = row().items_center().gap(Size::chat_mark_gap());
    if let Some(path) = chat.read_icon {
        when = when.child(icon(path, Size::chat_mark(), date));
    }
    let when = when.child(text(chat.time, Typeface::time(), date));
    let top = row().items_center().gap(4.0).h(20.0);
    let top = top.child(title).child(when);
    let mut under = row().items_center().gap(6.0).h(20.0);
    if let Some(draft) = chat.draft {
        under = under.child(text(draft, Typeface::chat_preview(), P::draft()));
    }
    under = under.child(line(chat.snippet, Typeface::chat_preview(), snippet).grow(1.0));
    if chat.mentioned {
        under = under.child(badge("@", P::badge_unread(), P::on_accent()));
    }
    if chat.unread > 0 {
        let (bg, fg) = unread_colors(chat.selected, chat.muted);
        under = under.child(badge(chat.unread.to_string(), bg, fg));
    } else if let Some(path) = chat.icon {
        under = under.child(icon(path, 14.0, meta));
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
    let color = if face.online {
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
