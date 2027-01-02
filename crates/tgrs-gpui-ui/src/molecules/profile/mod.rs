//! The parts of a profile in sections, with the measures of Telegram Desktop's
//! `info_profile_top_bar.style` and `info.style`.

use gpui::{Div, ElementId, Role, SharedString, Stateful, div, prelude::*, px};

use crate::{
    atoms::{
        avatar::{Avatar, avatar},
        button::{QR, icon, round_button},
        label::{line, text},
        ripple::ripple,
    },
    tokens::{Face, Lettered, NightPalette as P, Typeface, faded},
};

/// Height of the cover, without its buttons and with them.
const COVER: f32 = 184.0;
const COVER_WITH_BUTTONS: f32 = 236.0;
/// Width of the picture on the cover.
pub const PICTURE: f32 = 80.0;
/// The tops of what is on it.
const PICTURE_TOP: f32 = 24.0;
const NAME_TOP: f32 = 113.0;
const STATUS_TOP: f32 = 134.0;
/// At the sides of the name and the status.
const WORDS_SIDES: f32 = 48.0;
/// Height of a button, and what is beside and under them all and between two.
const BUTTON: f32 = 52.0;
const BUTTON_RADIUS: f32 = 8.0;
const BUTTONS_SIDES: f32 = 18.0;
const BUTTONS_BOTTOM: f32 = 16.0;
const BUTTONS_GAP: f32 = 10.0;
/// A button's icon, its top and that of the word under it.
const BUTTON_ICON: f32 = 23.0;
const BUTTON_ICON_TOP: f32 = 6.0;
const BUTTON_WORD_TOP: f32 = 30.0;
/// The round buttons at the top of the cover: their size, that of their icon, and how far they
/// are from its corner.
const CORNER: f32 = 40.0;
const CORNER_ICON: f32 = 20.0;
const CORNER_AT: [f32; 2] = [8.0, 7.0];
/// Around what is known: left, top, right, bottom.
const FIELD: [f32; 4] = [23.0, 9.0, 20.0, 7.0];
/// Between it and what it is.
const FIELD_GAP: f32 = 2.0;
/// What is at the right of the button for the QR code.
const QR_RIGHT: f32 = 15.0;
/// The left of a text after an icon or a picture.
const TEXT: f32 = 79.0;
/// Height of what is over the members, and the places of the icon and the words there.
const HEAD: f32 = 56.0;
const HEAD_ICON: [f32; 2] = [24.0, 14.0];
const HEAD_WORDS_TOP: f32 = 17.0;
/// Height of a member, the size and place of their picture, and the tops of the words.
const MEMBER: f32 = 58.0;
const MEMBER_PICTURE: f32 = 46.0;
const MEMBER_PICTURE_AT: [f32; 2] = [18.0, 6.0];
const MEMBER_NAME_TOP: f32 = 11.0;
const MEMBER_STATUS_TOP: f32 = 31.0;
/// What is free at the right of a member.
const MEMBER_RIGHT: f32 = 20.0;

fn small() -> Face {
    Typeface::scaled(13.0, 18.0)
}

/// The picture, the name and the status over `buttons`, which share the width, with `corner` at
/// the right of its top.
pub fn profile_cover(
    face: Div,
    name: impl Into<SharedString>,
    status: impl Into<SharedString>,
    buttons: Vec<Stateful<Div>>,
    corner: Stateful<Div>,
) -> Div {
    let centered = |part: Div, top| {
        let across = div().absolute().left_0().right_0().top(px(top));
        across.flex().justify_center().child(part)
    };
    let words = |words: Div, top| centered(words, top).px(px(WORDS_SIDES));
    let height = if buttons.is_empty() {
        COVER
    } else {
        COVER_WITH_BUTTONS
    };
    let name = line(name, Typeface::scaled(14.0, 20.0).bold(), P::option_text());
    let status = line(status, small(), P::option_hint());
    let [right, top] = CORNER_AT;
    let buttons = div()
        .absolute()
        .left(px(BUTTONS_SIDES))
        .right(px(BUTTONS_SIDES))
        .bottom(px(BUTTONS_BOTTOM))
        .h(px(BUTTON))
        .flex()
        .gap(px(BUTTONS_GAP))
        .children(buttons);
    let corner = div().absolute().top(px(top)).right(px(right)).child(corner);
    div()
        .relative()
        .w_full()
        .h(px(height))
        .flex_shrink_0()
        .bg(P::profile_cover())
        .child(centered(face, PICTURE_TOP))
        .child(words(name, NAME_TOP))
        .child(words(status, STATUS_TOP))
        .child(buttons)
        .child(corner)
}

/// A button of the cover: the SVG at `path` over a word.
pub fn cover_button(
    id: impl Into<ElementId>,
    path: &'static str,
    label: impl Into<SharedString>,
) -> Stateful<Div> {
    let label = label.into();
    let word = line(
        label.clone(),
        Typeface::scaled(11.0, 15.0),
        P::option_text(),
    );
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .flex_1()
        .min_w_0()
        .h(px(BUTTON))
        .pt(px(BUTTON_ICON_TOP))
        .px(px(4.0))
        .rounded(px(BUTTON_RADIUS))
        .bg(P::profile_button())
        .hover(|button| button.bg(P::surface()))
        .cursor_pointer()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(BUTTON_WORD_TOP - BUTTON_ICON_TOP - BUTTON_ICON))
        .children(ripple(P::ripple(), px(BUTTON_RADIUS)))
        .child(icon(path, BUTTON_ICON, P::option_text()))
        .child(word.max_w_full())
}

/// A round button at the top of the cover.
pub fn cover_corner(id: impl Into<ElementId>, path: &'static str) -> Stateful<Div> {
    round_button(id, CORNER)
        .hover(|button| button.bg(faded(P::surface(), 0.3)))
        .children(ripple(P::ripple(), px(CORNER / 2.0)))
        .child(icon(path, CORNER_ICON, P::option_text()))
}

/// Something to know about a chat: `value` over `label`, which says what it is; what it does
/// when it is clicked, if it is `clickable`, is the caller's.
pub fn profile_field(
    id: impl Into<ElementId>,
    value: impl Into<SharedString>,
    label: impl Into<SharedString>,
    clickable: bool,
) -> Stateful<Div> {
    let [left, top, right, bottom] = FIELD;
    let letters = Typeface::scaled(13.0, 19.0);
    let value = div()
        .w_full()
        .face(letters.clone())
        .text_color(P::text_primary())
        .child(value.into());
    let label = label.into();
    let words = div()
        .id(id)
        .w_full()
        .flex_shrink_0()
        .pl(px(left))
        .pt(px(top))
        .pr(px(right))
        .pb(px(bottom))
        .flex()
        .flex_col()
        .gap(px(FIELD_GAP))
        .child(value)
        .child(line(label.clone(), letters, P::option_hint()));
    if !clickable {
        return words;
    }
    words
        .role(Role::Button)
        .aria_label(label)
        .cursor_pointer()
        .hover(|field| field.bg(P::surface_elevated()))
}

/// `field` with `button` over its right end: beside it and not in it, for each is pressed on
/// its own.
pub fn with_button(field: Stateful<Div>, button: Stateful<Div>) -> Div {
    let button = div()
        .absolute()
        .top_0()
        .bottom_0()
        .right(px(QR_RIGHT))
        .flex()
        .items_center()
        .child(button);
    div()
        .relative()
        .w_full()
        .flex_shrink_0()
        .child(field.pr(px(QR + QR_RIGHT)))
        .child(button)
}

/// What is over the members: the SVG at `path` and how many there are.
pub fn members_head(path: &'static str, words: impl Into<SharedString>) -> Div {
    let [left, top] = HEAD_ICON;
    let drawn = icon(path, 24.0, P::option_icon()).absolute();
    let words = text(words, small().bold(), P::option_text()).absolute();
    div()
        .relative()
        .w_full()
        .h(px(HEAD))
        .flex_shrink_0()
        .child(drawn.left(px(left)).top(px(top)))
        .child(words.left(px(TEXT)).top(px(HEAD_WORDS_TOP)))
}

/// A member: their picture, their name over their status, and what they are in the group.
pub fn member_row(
    face: Avatar,
    name: impl Into<SharedString>,
    status: impl Into<SharedString>,
    role: Option<String>,
) -> Div {
    let color = if face.dot.is_some() {
        P::option_value()
    } else {
        P::option_hint()
    };
    let across = |top| {
        let across = div().absolute().left(px(TEXT)).right(px(MEMBER_RIGHT));
        across.top(px(top)).flex().gap(px(8.0))
    };
    let role = role.map(|role| text(role, small(), P::option_hint()));
    let name = line(name, small().bold(), P::option_text()).flex_1();
    let [left, top] = MEMBER_PICTURE_AT;
    // Telegram Desktop has no dot in this list
    let face = avatar(Avatar { dot: None, ..face }, MEMBER_PICTURE);
    div()
        .relative()
        .w_full()
        .h(px(MEMBER))
        .flex_shrink_0()
        .child(face.absolute().left(px(left)).top(px(top)))
        .child(across(MEMBER_NAME_TOP).child(name).children(role))
        .child(across(MEMBER_STATUS_TOP).child(line(status, small(), color)))
}
