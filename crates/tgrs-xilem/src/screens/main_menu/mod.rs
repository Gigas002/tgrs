//! The main menu at the left edge of the window (`[menus] main = "drawer"`), drawn from the
//! session's [`MainMenuVm`](tgrs_app::session::view_model::main_menu::MainMenuVm). Its measures
//! are those of Telegram Desktop's `window_main_menu.style`.

use tgrs_app::{
    bridge::BackendCommand,
    session::{Action, view_model::main_menu::HOMEPAGE},
};
use tgrs_assets::Icon;
use tgrs_xilem_ui::{
    atoms::{
        divider::h_divider,
        label::label,
        line::line,
        pressable::{Fill, pressable},
        scrolled::scrolled,
    },
    molecules::option_row::{OptionRow, Place, option_row},
    pointer_area::{AreaEvent, keep_clicks, pointer_area},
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
    view::{FlexExt, FlexSpacer, ZStackExt, flex_col, sized_box, transformed, zstack},
};

use super::{Any, act, overlays::face};
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// Its width.
const WIDTH: f64 = 274.0;
/// Height of what is about the user, with the line under it.
const COVER: f64 = 134.0;
/// Width of the user's picture, and its left and top.
const PICTURE: f64 = 48.0;
const PICTURE_AT: (f64, f64) = (24.0, 20.0);
/// The left of the user's name and status, and their tops.
const WORDS: f64 = 26.0;
const NAME: f64 = 84.0;
const STATUS: f64 = 103.0;
/// Over the first entry, and over and under a line between two.
const SKIP: f64 = 6.0;
/// The least height of what is under the entries.
const FOOT: f64 = 80.0;
/// The left of what is there, and what is under it.
const FOOT_LEFT: f64 = 25.0;
const FOOT_BOTTOM: f64 = 17.0;

/// The main menu over the window, if the theme has it there and it is open.
pub(super) fn main_menu(state: &mut AppState) -> Option<Any> {
    let vm = state.session.main_menu_vm()?;
    let theme = state.theme;
    let palette = theme.palette;
    let small = theme.scaled(13.0, 18.0);
    let place = |words: &str, face, color, top| {
        let words = sized_box(line(words, face, color)).padding(Padding {
            top: Length::px(top),
            ..Padding::horizontal(Length::px(WORDS))
        });
        let words = words.dims((Dim::Stretch, Dim::MaxContent));
        words.alignment(UnitPoint::TOP_LEFT)
    };
    let picture = transformed(face(state, &vm.me, PICTURE, theme)).translate(PICTURE_AT);
    let name = place(&vm.me.name, small.bold(), palette.option_text, NAME);
    let status = place(&vm.me.status, small, palette.option_hint, STATUS);
    let cover = zstack((
        picture.alignment(UnitPoint::TOP_LEFT),
        name,
        status,
        h_divider(theme).alignment(UnitPoint::BOTTOM),
    ))
    .dims((Dim::Stretch, Length::px(COVER)));
    let mut rows = Vec::new();
    for entry in vm.rows {
        if entry.divided {
            let around = Padding::vertical(Length::px(SKIP));
            rows.push(sized_box(h_divider(theme)).padding(around).boxed());
        }
        let option = OptionRow {
            icon: entry.icon.map(Icon::path),
            label: entry.title,
            ..OptionRow::default()
        };
        let action = entry.action;
        let row = option_row(option, Place::MENU, theme, move |state: &mut AppState| {
            if let Some(action) = action.clone() {
                state.dispatch(action);
            }
        });
        rows.push(row.boxed());
    }
    let homepage = Action::Command(BackendCommand::OpenUrl(HOMEPAGE.to_owned()));
    let tgrs = line("tgrs", small.bold(), palette.option_hint);
    let foot = flex_col((
        pressable(tgrs, Fill::NONE, Some(act(homepage))),
        line(&vm.version, small, palette.option_hint),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .main_axis_alignment(MainAxisAlignment::End)
    .gap(Length::px(3.0))
    .padding(Padding {
        left: Length::px(FOOT_LEFT),
        bottom: Length::px(FOOT_BOTTOM),
        ..Padding::ZERO
    })
    .height(Length::px(FOOT));
    let rows = flex_col(rows)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO);
    let entries = flex_col((rows, FlexSpacer::Flex(1.0), foot))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .padding(Padding::top(Length::px(SKIP)));
    let menu = flex_col((cover, scrolled(entries).must_fill(true).flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .background_color(palette.surface)
        .dims((Length::px(WIDTH), Dim::Stretch));
    let everywhere = || (Dim::Stretch, Dim::Stretch);
    let behind = sized_box(label(""))
        .dims(everywhere())
        .background_color(palette.dim);
    let behind = pointer_area(behind, |state: &mut AppState, event| {
        if matches!(event, AreaEvent::Press { .. }) {
            state.dispatch(Action::CloseOverlay);
        }
    });
    let menu = keep_clicks(menu).alignment(UnitPoint::LEFT);
    let over = zstack((behind.dims(everywhere()), menu)).dims(everywhere());
    Some(over.boxed())
}
