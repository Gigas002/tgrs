//! Rows of a list.

use std::ops::Range;

use gpui::{
    Div, ElementId, HighlightStyle, Pixels, Rgba, SharedString, Stateful, StyledText, div,
    prelude::*, px,
};

use crate::{
    atoms::{
        avatar::{Avatar, avatar},
        button::icon,
        message_time::Marks,
        tag::{badge, unread_badge},
    },
    tokens::{Control, Lettered, NightPalette as P, Outlined, Size, Typeface},
};

/// Height of a [`chat_row`].
pub fn chat_row_height() -> Pixels {
    let padding = Control::ChatRow.style().padding;
    px(46.0) + padding.map_or_else(Size::sm, |[_, y]| y) * 2.0
}

/// A chat or a forum's topic in a list.
#[derive(Debug, Clone, Default)]
pub struct ChatRow {
    /// Its picture, if they are shown.
    pub avatar: Option<Avatar>,
    /// Its name.
    pub title: SharedString,
    /// The SVG before its name, for what kind of chat it is.
    pub kind: Option<&'static str>,
    /// The check marks before the time.
    pub marks: Option<Marks>,
    /// The time of the last message.
    pub time: SharedString,
    /// What is before the last message in a color of its own; may be empty.
    pub lead: SharedString,
    /// The last message.
    pub snippet: SharedString,
    /// The parts of it that have the color of the name.
    pub bright: Vec<Range<usize>>,
    /// The word before a draft.
    pub draft: Option<SharedString>,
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
    name: fn() -> Rgba,
    date: fn() -> Rgba,
    sent: fn() -> Rgba,
    lead: fn() -> Rgba,
    text: fn() -> Rgba,
    draft: fn() -> Rgba,
    icon: fn() -> Rgba,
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
fn last_message(chat: &ChatRow, colors: &Colors) -> StyledText {
    let in_color = |color: Rgba| HighlightStyle {
        color: Some(color.into()),
        ..HighlightStyle::default()
    };
    let (words, before) = if chat.lead.is_empty() {
        (chat.snippet.clone(), 0)
    } else {
        let words = format!("{} {}", chat.lead, chat.snippet);
        (words.into(), chat.lead.len() + 1)
    };
    let lead = (before > 0).then(|| (0..before - 1, in_color((colors.lead)())));
    let bright = chat.bright.iter();
    let bright = bright.map(|part| {
        let part = part.start + before..part.end + before;
        (part, in_color((colors.name)()))
    });
    StyledText::new(words).with_highlights(lead.into_iter().chain(bright))
}

/// A row for `chat`, as wide as there is space.
pub fn chat_row(id: impl Into<ElementId>, chat: ChatRow) -> Stateful<Div> {
    let (bg, hovered) = if chat.selected {
        (P::surface_selected(), P::surface_selected_hover())
    } else {
        (P::surface(), P::surface_hover())
    };
    let colors = if chat.selected { ACTIVE } else { USUAL };
    let style = Control::ChatRow.style_unless(chat.selected);
    let name = style.foreground.unwrap_or_else(colors.name);

    let line = || div().flex().items_center().h(px(20.0));
    let words = || div().flex_1().min_w_0().truncate();
    let marks = chat.marks.map(|marks| {
        let size = Size::chat_mark();
        let room = if marks.two {
            Size::chat_read_room()
        } else {
            Size::chat_sent_room()
        };
        icon(marks.path, size.into(), (colors.sent)()).mr(room - size)
    });
    let when = div()
        .flex_shrink_0()
        .flex()
        .items_center()
        .gap(Size::chat_mark_gap())
        .face(Typeface::time())
        .text_color((colors.date)())
        .children(marks)
        .child(chat.time.clone());
    let kind = chat.kind;
    let kind = kind.map(|path| icon(path, Size::chat_kind().into(), name));
    let title = words().face(Typeface::chat_name()).text_color(name);
    let title = div()
        .flex_1()
        .min_w_0()
        .flex()
        .items_center()
        .gap(px(3.0))
        .children(kind)
        .child(title.child(chat.title.clone()));
    let top = line().gap(px(4.0)).child(title).child(when);

    let message = words()
        .face(Typeface::chat_preview())
        .text_color((colors.text)())
        .child(last_message(&chat, &colors));
    let draft = chat.draft.map(|draft| {
        let draft = div().flex_shrink_0().child(draft);
        let draft = draft.face(Typeface::chat_preview());
        draft.text_color((colors.draft)())
    });
    let at_the_end = if chat.unread > 0 {
        Some(unread_badge(chat.unread, chat.selected, chat.muted).into_any_element())
    } else {
        let size = Size::chat_pin_size().into();
        let icon = chat.icon.map(|path| icon(path, size, (colors.icon)()));
        icon.map(IntoElement::into_any_element)
    };
    let mentioned = chat.mentioned;
    let under = line()
        .gap(px(6.0))
        .children(draft)
        .child(message)
        .children(mentioned.then(|| badge("@", (P::badge_unread(), P::on_accent()))))
        .children(at_the_end);

    let picture = chat.avatar.map(|face| {
        let dot = |dot: [Rgba; 2]| {
            if chat.selected {
                [P::active_online(), P::active_ring()]
            } else {
                dot
            }
        };
        let face = Avatar {
            dot: face.dot.map(dot),
            ..face
        };
        avatar(face, Size::chat_avatar().into())
    });
    let texts = div().flex_1().min_w_0().flex().flex_col();
    let texts = texts.gap(Size::chat_line_gap()).child(top).child(under);
    let [x, _] = style.padding.unwrap_or([px(10.0); 2]);
    let hovered = style.hover.unwrap_or(hovered);
    div()
        .id(id)
        .w_full()
        .flex_shrink_0()
        .h(chat_row_height())
        .px(x)
        .gap(Size::chat_gap())
        .flex()
        .items_center()
        .rounded(style.radius.unwrap_or_default())
        .outlined(&style)
        .bg(style.background.unwrap_or(bg))
        .hover(move |row| row.bg(hovered))
        .cursor_pointer()
        .children(picture)
        .child(texts)
}

/// `primary` over `secondary` (left out when empty), after the SVG at `path`; `clickable`
/// adds the hover and the pointer.
pub fn two_line_row(
    id: impl Into<ElementId>,
    path: Option<&'static str>,
    primary: impl Into<SharedString>,
    secondary: impl Into<SharedString>,
    clickable: bool,
) -> Stateful<Div> {
    let secondary = secondary.into();
    div()
        .id(id)
        .px(px(12.))
        .py(px(9.))
        .rounded(Size::radius())
        .when(clickable, |row| {
            row.hover(|st| st.bg(P::surface_hover())).cursor_pointer()
        })
        .flex()
        .flex_col()
        .gap(px(2.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .text_size(Size::body())
                .text_color(P::text_primary())
                .children(path.map(|path| icon(path, 16., P::text_secondary())))
                .child(primary.into()),
        )
        .when(!secondary.is_empty(), |row| {
            row.child(
                div()
                    .text_size(Size::small())
                    .text_color(P::text_secondary())
                    .child(secondary),
            )
        })
}
