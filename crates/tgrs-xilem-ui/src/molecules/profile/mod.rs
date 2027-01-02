//! The parts of a profile in sections, with the measures of Telegram Desktop's
//! `info_profile_top_bar.style` and `info.style`.

use xilem::{
    AnyWidgetView, TextAlign, WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::{
            Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{FlexExt, FlexSpacer, ZStackExt, flex_col, flex_row, sized_box, transformed, zstack},
};

use crate::{
    atoms::{
        avatar::{Avatar, avatar},
        button::QR,
        label::paragraph,
        line::line,
        push_button::button,
    },
    classes::ClassExt,
    icons::svg_icon,
    tokens::{Face, Theme},
};

/// Height of the cover, without its buttons and with them.
const COVER: f64 = 184.0;
const COVER_WITH_BUTTONS: f64 = 236.0;
/// Width of the picture on the cover.
pub const PICTURE: f64 = 80.0;
/// The tops of what is on it.
const PICTURE_TOP: f64 = 24.0;
const NAME_TOP: f64 = 113.0;
const STATUS_TOP: f64 = 134.0;
/// Heights of the name and the status, and what is at their sides.
const NAME: f64 = 20.0;
const STATUS: f64 = 18.0;
const WORDS_SIDES: f64 = 48.0;
/// Height of a button, and what is beside and under them all and between two.
const BUTTON: f64 = 52.0;
const BUTTONS_SIDES: f64 = 18.0;
const BUTTONS_BOTTOM: f64 = 16.0;
const BUTTONS_GAP: f64 = 10.0;
/// A button's icon, its top and that of the word under it.
const BUTTON_ICON: f64 = 23.0;
const BUTTON_ICON_TOP: f64 = 6.0;
const BUTTON_WORD_TOP: f64 = 30.0;
/// The round button at the top of the cover: its size, that of its icon, and how far it is from
/// the corner.
const CORNER: f64 = 40.0;
const CORNER_ICON: f64 = 20.0;
const CORNER_AT: (f64, f64) = (8.0, 7.0);
/// Around what is known: left, top, right, bottom.
const FIELD: [f64; 4] = [23.0, 9.0, 20.0, 7.0];
/// Between it and what it is.
const FIELD_GAP: f64 = 2.0;
/// What is at the right of the button for the QR code.
const QR_RIGHT: f64 = 15.0;
/// The left of a text after an icon or a picture.
const TEXT: f64 = 79.0;
/// Height of what is over the members, and the places of the icon and the words there.
const HEAD: f64 = 56.0;
const HEAD_ICON: f64 = 24.0;
const HEAD_ICON_AT: (f64, f64) = (24.0, 14.0);
const HEAD_WORDS_TOP: f64 = 17.0;
/// Height of a member, the size and place of their picture, and the tops of the words.
const MEMBER: f64 = 58.0;
const MEMBER_PICTURE: f64 = 46.0;
const MEMBER_PICTURE_AT: (f64, f64) = (18.0, 6.0);
const MEMBER_NAME_TOP: f64 = 11.0;
const MEMBER_STATUS_TOP: f64 = 31.0;
/// What is free at the right of a member.
const MEMBER_RIGHT: f64 = 20.0;

type Any<State> = Box<AnyWidgetView<State>>;

fn small(theme: Theme) -> Face {
    theme.scaled(13.0, 18.0)
}

fn padding([left, top, right, bottom]: [f64; 4]) -> Padding {
    Padding {
        left: Length::px(left),
        top: Length::px(top),
        right: Length::px(right),
        bottom: Length::px(bottom),
    }
}

/// `inside` over the whole width, `left` and `right` of it free, and its top at `top`.
fn across<State: 'static>(
    inside: impl WidgetView<State>,
    [left, top, right]: [f64; 3],
) -> impl WidgetView<State> {
    sized_box(inside)
        .padding(padding([left, top, right, 0.0]))
        .dims((Dim::Stretch, Dim::MaxContent))
}

/// The picture `face`, the name and the status over `buttons`, which share the width, with
/// `corner` at the right of its top.
pub fn profile_cover<State: 'static>(
    face: impl WidgetView<State>,
    [name, status]: [&str; 2],
    buttons: Vec<Any<State>>,
    corner: impl WidgetView<State>,
    theme: Theme,
) -> impl WidgetView<State> {
    let palette = theme.palette;
    let words = |words: &str, face, color, height| {
        sized_box(line(words, face, color))
            .padding(Padding::horizontal(Length::px(WORDS_SIDES)))
            .height(Length::px(height))
    };
    let space = |over: f64| FlexSpacer::Fixed(Length::px(over));
    let bold = theme.scaled(14.0, 20.0).bold();
    let height = if buttons.is_empty() {
        COVER
    } else {
        COVER_WITH_BUTTONS
    };
    let about = flex_col((
        space(PICTURE_TOP),
        face,
        space(NAME_TOP - PICTURE_TOP - PICTURE),
        words(name, bold, palette.option_text, NAME),
        space(STATUS_TOP - NAME_TOP - NAME),
        words(status, small(theme), palette.option_hint, STATUS),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::ZERO)
    .dims((Dim::Stretch, Dim::Stretch));
    let buttons = buttons.into_iter().map(|button| button.flex(1.0));
    let buttons = flex_row(buttons.collect::<Vec<_>>())
        .gap(Length::px(BUTTONS_GAP))
        .padding(padding([BUTTONS_SIDES, 0.0, BUTTONS_SIDES, BUTTONS_BOTTOM]))
        .dims((Dim::Stretch, Length::px(BUTTON + BUTTONS_BOTTOM)));
    let (right, top) = CORNER_AT;
    let corner = transformed(corner).translate((-right, top));
    zstack((
        about,
        buttons.alignment(UnitPoint::BOTTOM),
        corner.alignment(UnitPoint::TOP_RIGHT),
    ))
    .background_color(palette.profile_cover)
    .dims((Dim::Stretch, Length::px(height)))
}

/// A button of the cover: the SVG at `path` over a word.
pub fn cover_button<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    path: &'static str,
    label: &str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let color = theme.palette.option_text;
    let between = BUTTON_WORD_TOP - BUTTON_ICON_TOP - BUTTON_ICON;
    let shown = flex_col((
        svg_icon(path, color, BUTTON_ICON),
        line(label, theme.scaled(11.0, 15.0), color),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(between))
    .padding(padding([4.0, BUTTON_ICON_TOP, 4.0, 0.0]))
    .dims((Dim::Stretch, Dim::Stretch));
    button(shown, on_click)
        .with_class("cover-button")
        .dims((Dim::Stretch, Length::px(BUTTON)))
}

/// A round button at the top of the cover.
pub fn cover_corner<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    path: &'static str,
    theme: Theme,
    on_click: F,
) -> impl WidgetView<State> + use<State, F> {
    let icon = svg_icon(path, theme.palette.option_text, CORNER_ICON);
    button(icon, on_click)
        .with_class("cover-corner")
        .dims((Length::px(CORNER), Length::px(CORNER)))
}

/// Something to know about a chat: `value` over `label`, which says what it is. It does
/// `on_click` when it is clicked, if there is that; `beside` is a button for its QR code.
pub fn profile_field<State: 'static, F: Fn(&mut State) + Send + Sync + 'static>(
    [value, label]: [&str; 2],
    beside: Option<impl WidgetView<State>>,
    theme: Theme,
    on_click: Option<F>,
) -> Any<State> {
    let palette = theme.palette;
    let letters = theme.scaled(13.0, 19.0);
    let [left, top, right, bottom] = FIELD;
    let right = if beside.is_some() {
        QR + QR_RIGHT
    } else {
        right
    };
    let words = flex_col((
        paragraph(value, letters, palette.text_primary, TextAlign::Start),
        line(label, letters, palette.option_hint),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(FIELD_GAP))
    .padding(padding([left, top, right, bottom]))
    .dims((Dim::Stretch, Dim::MaxContent));
    let words = match on_click {
        Some(on_click) => {
            let button = button(words, on_click).with_class("option-row");
            button.width(Dim::Stretch).boxed()
        }
        None => words.boxed(),
    };
    let Some(beside) = beside else {
        return words;
    };
    let beside = transformed(beside).translate((-QR_RIGHT, 0.0));
    zstack((words, beside.alignment(UnitPoint::RIGHT)))
        .width(Dim::Stretch)
        .boxed()
}

/// What is over the members: the SVG at `path` and how many there are.
pub fn members_head<State: 'static>(
    path: &'static str,
    words: &str,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let palette = theme.palette;
    let icon = transformed(svg_icon(path, palette.option_icon, HEAD_ICON)).translate(HEAD_ICON_AT);
    let words = line(words, small(theme).bold(), palette.option_text);
    let words = across(words, [TEXT, HEAD_WORDS_TOP, MEMBER_RIGHT]);
    zstack((
        icon.alignment(UnitPoint::TOP_LEFT),
        words.alignment(UnitPoint::TOP_LEFT),
    ))
    .dims((Dim::Stretch, Length::px(HEAD)))
}

/// A member: their picture, their name over their status, and what they are in the group.
pub fn member_row<State: 'static>(
    face: Avatar,
    [name, status]: [&str; 2],
    role: Option<&str>,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let palette = theme.palette;
    let color = if face.dot.is_some() {
        palette.option_value
    } else {
        palette.option_hint
    };
    // Telegram Desktop has no dot in this list
    let face = avatar(Avatar { dot: None, ..face }, MEMBER_PICTURE, theme);
    let face = transformed(face).translate(MEMBER_PICTURE_AT);
    let name = line(name, small(theme).bold(), palette.option_text);
    let role = role.map(|role| line(role, small(theme), palette.option_hint));
    let name = flex_row((name.flex(1.0), role))
        .main_axis_alignment(MainAxisAlignment::Start)
        .gap(Length::px(8.0));
    let status = line(status, small(theme), color);
    zstack((
        face.alignment(UnitPoint::TOP_LEFT),
        across(name, [TEXT, MEMBER_NAME_TOP, MEMBER_RIGHT]).alignment(UnitPoint::TOP_LEFT),
        across(status, [TEXT, MEMBER_STATUS_TOP, MEMBER_RIGHT]).alignment(UnitPoint::TOP_LEFT),
    ))
    .dims((Dim::Stretch, Length::px(MEMBER)))
}
