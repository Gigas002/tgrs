//! What is open where each line of it is one line (`[panels.info] rows = "plain"`), with the
//! measures of Telegram Desktop's `settings.style` and `info.style`.

use tgrs_app::{
    session::{
        Action,
        view_model::drawer::{DrawerRow, DrawerVm, MeVm},
    },
    theme::panels::Panel,
};
use tgrs_assets::Icon;
use tgrs_xilem_ui::{
    atoms::{
        button::{QR, qr_button, svg_icon_button},
        line::line,
        scrolled::scrolled,
    },
    molecules::option_row::{OptionRow, Place, option_divider, option_row},
    tokens::{Theme, sides},
};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::{
            Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{FlexExt, ZStackExt, flex_col, flex_row, sized_box, transformed, zstack},
};

use super::{Any, act, drawer_row, face, flow, list, over_rows, profile_header, small_button};
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// Height of the head of a box.
const HEAD: f64 = 56.0;
/// The left of its title, without a button to go back and with one.
const TITLE: f64 = 24.0;
const TITLE_AFTER_BACK: f64 = 60.0;
/// Width of its buttons, and what is beside them.
const HEAD_BUTTON: f64 = 40.0;
const BACK_LEFT: f64 = 6.0;
const CLOSE_RIGHT: f64 = 8.0;
/// At the sides of a text.
const SIDES: f64 = 22.0;
/// At the sides of a line that says two things, which has space of its own.
const FOUND_SIDES: f64 = 10.0;
/// Over and under a divider.
const SKIP: f64 = 6.0;
/// Under everything.
const BOTTOM: f64 = 8.0;
/// Height of what is about the user, on top of Settings.
const COVER: f64 = 96.0;
/// Width of the user's picture, and its left and top.
const PICTURE: f64 = 72.0;
const PICTURE_AT: (f64, f64) = (22.0, 8.0);
/// The left of what is beside it, and the tops of that.
const WORDS: f64 = 112.0;
const NAME: f64 = 12.0;
const PHONE: f64 = 37.0;
const USERNAME: f64 = 58.0;
/// What is free at its right.
const COVER_RIGHT: f64 = 20.0;
/// What is at the right of the button for the QR code.
const QR_RIGHT: f64 = 15.0;

/// A button of the head, whose icon takes the press.
fn head_button(icon: Icon, action: Action, theme: Theme) -> Any {
    let button = svg_icon_button(icon.path(), false, theme, act(action));
    flex_row((button,))
        .main_axis_alignment(MainAxisAlignment::Center)
        .width(Length::px(HEAD_BUTTON))
        .boxed()
}

/// `part` with space at its sides.
fn padded(part: Any) -> Any {
    let around = Padding {
        bottom: Length::px(BOTTOM),
        ..Padding::horizontal(Length::px(SIDES))
    };
    sized_box(part).padding(around).width(Dim::Stretch).boxed()
}

/// `vm`, each line of it in one line.
pub(super) fn plain_drawer(state: &mut AppState, mut vm: DrawerVm, theme: Theme) -> Any {
    let (panels, palette) = (&state.settings.theme.panels, theme.palette);
    let height = if state.session.modal_overlay(panels) {
        HEAD
    } else {
        f64::from(panels.get(Panel::Header).size)
    };
    let me = vm.me.take();
    let subtitle = Some(std::mem::take(&mut vm.subtitle));
    let subtitle = subtitle.filter(|words| !words.is_empty() && me.is_none());
    let title = theme.scaled(16.0, 22.0).bold();
    let title = line(&vm.title, title, palette.option_text);
    let small = theme.scaled(13.0, 18.0);
    let subtitle = subtitle.map(|words| line(&words, small, palette.option_hint));
    let left = if vm.back.is_some() { 0.0 } else { TITLE };
    let back = vm.back.take().map(|action| {
        let after = TITLE_AFTER_BACK - HEAD_BUTTON - BACK_LEFT;
        sized_box(head_button(Icon::Back, action, theme)).padding(Padding {
            left: Length::px(BACK_LEFT),
            right: Length::px(after),
            ..Padding::ZERO
        })
    });
    let words = flex_col((title, subtitle))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::ZERO)
        .height(Dim::MaxContent);
    let close = head_button(Icon::Close, Action::CloseOverlay, theme);
    let head = flex_row((back, words.flex(1.0), close))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::ZERO)
        .padding(Padding {
            left: Length::px(left),
            right: Length::px(CLOSE_RIGHT),
            ..Padding::ZERO
        })
        .dims((Dim::Stretch, Length::px(height)));
    let body = scrolled(plain_body(state, me, vm, theme));
    flex_col((head, body.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .boxed()
}

fn plain_body(state: &mut AppState, me: Option<MeVm>, mut vm: DrawerVm, theme: Theme) -> Any {
    let bulk = vm.bulk.take().into_iter();
    let rows: Vec<_> = bulk.chain(std::mem::take(&mut vm.rows)).collect();
    let mut bare = me.is_none();
    let mut parts = Vec::new();
    parts.extend(me.map(|me| settings_cover(state, me, theme)));
    let header = vm.profile.take();
    let mut over = Vec::new();
    over.extend(header.map(|profile| profile_header(state, profile, theme)));
    over.extend(over_rows(state, &mut vm, theme));
    bare &= over.is_empty();
    parts.extend(over.into_iter().map(padded));
    let mut top = 0.0;
    for (i, row) in rows.into_iter().enumerate() {
        if row.divided {
            let over = if i == 0 { 0.0 } else { SKIP };
            let around = Padding {
                top: Length::px(over),
                bottom: Length::px(SKIP),
                ..Padding::ZERO
            };
            let divider = sized_box(option_divider(theme)).padding(around);
            parts.push(divider.boxed());
        } else if i == 0 && bare {
            top = SKIP;
        }
        parts.push(plain_row(row, theme));
    }
    let under = super::under_rows(state, vm, theme);
    parts.extend(under.into_iter().map(padded));
    sized_box(list(0.0, parts))
        .padding(Padding {
            top: Length::px(top),
            bottom: Length::px(BOTTOM + SKIP),
            ..Padding::ZERO
        })
        .boxed()
}

/// The user on top of Settings.
fn settings_cover(state: &mut AppState, me: MeVm, theme: Theme) -> Any {
    let palette = theme.palette;
    let small = theme.scaled(13.0, 18.0);
    let beside_qr = COVER_RIGHT + QR + COVER_RIGHT;
    let at = |words: &str, face, color, top, right| {
        let words = sized_box(line(words, face, color)).padding(Padding {
            top: Length::px(top),
            left: Length::px(WORDS),
            right: Length::px(right),
            bottom: Length::ZERO,
        });
        let words = words.dims((Dim::Stretch, Dim::MaxContent));
        words.alignment(UnitPoint::TOP_LEFT)
    };
    let picture = transformed(face(state, &me.profile, PICTURE, theme)).translate(PICTURE_AT);
    let letters = theme.scaled(16.0, 22.0).bold();
    let name = at(
        &me.profile.name,
        letters,
        palette.option_text,
        NAME,
        beside_qr,
    );
    let phone = at(&me.phone, small, palette.text_primary, PHONE, beside_qr);
    let hint = palette.option_hint;
    let username = at(&me.username, small, hint, USERNAME, COVER_RIGHT);
    let qr = me.qr.map(|action| {
        let button = qr_button(Icon::QrCode.path(), theme, act(action));
        let button = transformed(button).translate((-QR_RIGHT, 0.0));
        button.alignment(UnitPoint::RIGHT)
    });
    let picture = picture.alignment(UnitPoint::TOP_LEFT);
    zstack((picture, name, phone, username, qr))
        .dims((Dim::Stretch, Length::px(COVER)))
        .boxed()
}

fn plain_row(row: DrawerRow, theme: Theme) -> Any {
    if !row.explained {
        let row = sized_box(drawer_row(row, theme));
        return row.padding(sides([FOUND_SIDES, 0.0])).boxed();
    }
    let place = if row.icon.is_some() && row.on.is_none() {
        Place::SETTING
    } else {
        Place::PLAIN_SETTING
    };
    option(row, place, theme)
}

/// `row` as a line that says one thing.
pub(super) fn option(row: DrawerRow, place: Place, theme: Theme) -> Any {
    // The switch says what the box before it did
    let shown = row.icon.filter(|_| row.on.is_none());
    let option = OptionRow {
        icon: shown.map(Icon::path),
        label: row.title,
        value: row.value,
        on: row.on,
        danger: row.danger,
    };
    let action = row.action;
    let line = option_row(option, place, theme, move |state: &mut AppState| {
        if let Some(action) = action.clone() {
            state.dispatch(action);
        }
    });
    if row.sides.is_empty() {
        return line.boxed();
    }
    let sides = row.sides.into_iter().map(|tab| small_button(tab, theme));
    list(0.0, vec![line.boxed(), padded(flow(4.0, sides))])
}
