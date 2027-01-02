//! The parts of a profile in sections, with the measures of Telegram Desktop's
//! `info_profile_top_bar.style` and `info.style`.

use rune::{El, col, el, row};

use crate::{
    atoms::{
        avatar::{Avatar, avatar},
        button::pressable,
        label::{line, paragraph, strong, strong_line, text},
        ripple::ripple,
    },
    icons::icon,
    tokens::{NightPalette as P, Typeface},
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
/// Width of the button for the QR code, that of its icon, and what is at its right.
const QR: f32 = 34.0;
const QR_ICON: f32 = 24.0;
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

fn small() -> rune::tok::TextStyle {
    Typeface::scaled(13.0, 18.0)
}

/// The picture, the name and the status over `buttons`, which share the width, with `corner` at
/// the right of its top.
pub fn profile_cover(
    face: El,
    name: &str,
    status: &str,
    buttons: impl IntoIterator<Item = El>,
    corner: El,
) -> El {
    let centered = |part: El, top| {
        let across = row().w_full().justify_center().absolute(0.0, top);
        across.child(part)
    };
    let words = |words: El, top| centered(words.shrink(), top).px(WORDS_SIDES);
    let buttons: Vec<_> = buttons.into_iter().collect();
    let height = if buttons.is_empty() {
        COVER
    } else {
        COVER_WITH_BUTTONS
    };
    let name = strong_line(name, Typeface::scaled(14.0, 20.0), P::option_text());
    let status = line(status, small(), P::option_hint());
    let [right, top] = CORNER_AT;
    let buttons = row()
        .pin(
            Some(BUTTONS_SIDES),
            None,
            Some(BUTTONS_SIDES),
            Some(BUTTONS_BOTTOM),
        )
        .h(BUTTON)
        .gap(BUTTONS_GAP)
        .children(buttons);
    el().w_full()
        .h(height)
        .shrink_by(0.0)
        .fill(P::profile_cover())
        .child(centered(face, PICTURE_TOP))
        .child(words(name, NAME_TOP))
        .child(words(status, STATUS_TOP))
        .child(buttons)
        .child(corner.pin(None, Some(top), Some(right), None))
}

/// A button of the cover: the SVG at `path` over a word.
pub fn cover_button(path: &'static str, label: &str) -> El {
    let word = line(label, Typeface::scaled(11.0, 15.0), P::option_text());
    let button = pressable(
        col()
            .grow(1.0)
            .flex_basis(0.0)
            .min_w(0.0)
            .h(BUTTON)
            .radius(BUTTON_RADIUS),
    )
    .label(label)
    .fill(P::profile_button())
    .hover_fill(P::surface())
    .items_center()
    .pt(BUTTON_ICON_TOP)
    .px(4.0)
    .gap(BUTTON_WORD_TOP - BUTTON_ICON_TOP - BUTTON_ICON);
    ripple(button, P::ripple(), BUTTON_RADIUS)
        .child(icon(path, BUTTON_ICON, P::option_text()))
        .child(word.shrink())
}

/// A round button at the top of the cover.
pub fn cover_corner(path: &'static str) -> El {
    let button = pressable(el().size(CORNER, CORNER).radius(CORNER / 2.0).center())
        .hover_fill(P::surface().alpha(0.3));
    ripple(button, P::ripple(), CORNER / 2.0).child(icon(path, CORNER_ICON, P::option_text()))
}

/// Something to know about a chat: `value` over `label`, which says what it is; what it does
/// when it is clicked, if it is `clickable`, is the caller's.
pub fn profile_field(value: &str, label: &str, clickable: bool) -> El {
    let [left, top, right, bottom] = FIELD;
    let letters = Typeface::scaled(13.0, 19.0);
    let words = col()
        .w_full()
        .pl(left)
        .pt(top)
        .pr(right)
        .pb(bottom)
        .gap(FIELD_GAP)
        .shrink_by(0.0)
        .child(paragraph(value, letters, P::text_primary()))
        .child(line(label, letters, P::option_hint()));
    if !clickable {
        return words;
    }
    pressable(words)
        .label(label)
        .hover_fill(P::surface_elevated())
}

/// `field` with `button` over its right end: beside it and not in it, for each is pressed on
/// its own.
pub fn with_button(field: El, button: El) -> El {
    let button = col()
        .pin(None, Some(0.0), Some(QR_RIGHT), Some(0.0))
        .justify_center()
        .child(button);
    el().w_full()
        .shrink_by(0.0)
        .child(field.pr(QR + QR_RIGHT))
        .child(button)
}

/// The button for a QR code.
pub fn qr_button(path: &'static str) -> El {
    let button = pressable(el().size(QR, QR).radius(QR / 2.0).center())
        .label("QR")
        .hover_fill(P::surface_elevated());
    ripple(button, P::ripple(), QR / 2.0).child(icon(path, QR_ICON, P::option_value()))
}

/// What is over the members: the SVG at `path` and how many there are.
pub fn members_head(path: &'static str, words: &str) -> El {
    let [left, top] = HEAD_ICON;
    el().w_full()
        .h(HEAD)
        .shrink_by(0.0)
        .child(icon(path, 24.0, P::option_icon()).absolute(left, top))
        .child(strong(words, small(), P::option_text()).absolute(TEXT, HEAD_WORDS_TOP))
}

/// A member: their picture, their name over their status, and what they are in the group.
pub fn member_row(face: Avatar<'_>, name: &str, status: &str, role: Option<&str>) -> El {
    let color = if face.dot.is_some() {
        P::option_value()
    } else {
        P::option_hint()
    };
    let [left, top] = MEMBER_PICTURE_AT;
    let role = role.map(|role| text(role, small(), P::option_hint()).shrink_by(0.0));
    let name = strong_line(name, small(), P::option_text());
    let first = row()
        .pin(Some(TEXT), Some(MEMBER_NAME_TOP), Some(MEMBER_RIGHT), None)
        .gap(8.0)
        .child(name.grow(1.0).shrink())
        .children(role);
    let second = row()
        .pin(
            Some(TEXT),
            Some(MEMBER_STATUS_TOP),
            Some(MEMBER_RIGHT),
            None,
        )
        .child(line(status, small(), color).shrink());
    // Telegram Desktop has no dot in this list
    let face = Avatar { dot: None, ..face };
    el().w_full()
        .h(MEMBER)
        .shrink_by(0.0)
        .child(avatar(face, MEMBER_PICTURE).absolute(left, top))
        .child(first)
        .child(second)
}
