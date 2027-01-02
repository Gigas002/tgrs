//! The main menu that comes from the left edge of the window (`[menus] main = "drawer"`), drawn
//! from the session's [`MainMenuVm`](tgrs_app::session::view_model::main_menu::MainMenuVm).
//! Its measures are those of Telegram Desktop's `window_main_menu.style`.

use rune::{Anim, Curve, Easing, El, ScrollSpec, Transition, col, el};
use tgrs_app::{
    bridge::BackendCommand,
    session::{Action, view_model::main_menu::HOMEPAGE},
};
use tgrs_assets::Icon;
use tgrs_rune_ui::{
    atoms::label::{line, strong, strong_line, text},
    molecules::option_row::{OptionRow, Place, option_row},
    tokens::{NightPalette as P, Typeface},
};

use crate::app::{TelegramApp, run};

/// Its width.
const WIDTH: f32 = 274.0;
/// Height of what is about the user, with the line under it.
const COVER: f32 = 134.0;
/// Width of the user's picture, and its left and top.
const PICTURE: f32 = 48.0;
const PICTURE_AT: [f32; 2] = [24.0, 20.0];
/// The left of the user's name and status, and their tops.
const WORDS: f32 = 26.0;
const NAME: f32 = 84.0;
const STATUS: f32 = 103.0;
/// Over the first entry, and over and under a line between two.
const SKIP: f32 = 6.0;
/// The least height of what is under the entries.
const FOOT: f32 = 80.0;
/// The left of what is there, and what is under it.
const FOOT_LEFT: f32 = 25.0;
const FOOT_BOTTOM: f32 = 17.0;
/// Seconds it takes to come and to go.
const TURN: f32 = 0.2;

impl TelegramApp {
    /// The main menu over the window, if the theme has it there and it is open.
    pub(crate) fn main_menu(&self) -> Option<El> {
        let vm = self.session.main_menu_vm()?;
        let small = Typeface::scaled(13.0, 18.0);
        let place = |words: El, y| words.absolute(WORDS, y).w(WIDTH - 2.0 * WORDS);
        let [x, y] = PICTURE_AT;
        let separator = || el().w_full().h(1.0).shrink_by(0.0).fill(P::border());
        let cover = el()
            .w_full()
            .h(COVER)
            .shrink_by(0.0)
            .child(self.face(&vm.me, PICTURE).absolute(x, y))
            .child(place(
                strong_line(vm.me.name, small, P::option_text()),
                NAME,
            ))
            .child(place(line(vm.me.status, small, P::option_hint()), STATUS))
            .child(separator().absolute(0.0, COVER - 1.0));
        let rows = vm.rows.iter().enumerate().flat_map(|(at, entry)| {
            let option = OptionRow {
                icon: entry.icon.map(Icon::path),
                label: &entry.title,
                ..OptionRow::default()
            };
            let shown = option_row(option, Place::MENU).key(format!("main menu {at}"));
            let shown = match &entry.action {
                Some(action) => shown.on_press(run(action.clone())),
                None => shown,
            };
            let line = separator().my(SKIP).key(format!("over {at}"));
            entry.divided.then_some(line).into_iter().chain([shown])
        });
        let homepage = Action::Command(BackendCommand::OpenUrl(HOMEPAGE.to_owned()));
        let foot = col()
            .grow(1.0)
            .min_h(FOOT)
            .justify_end()
            .items_start()
            .pl(FOOT_LEFT)
            .pb(FOOT_BOTTOM)
            .gap(3.0)
            .child(
                strong("tgrs", small, P::option_hint())
                    .key("homepage")
                    .cursor(rune::Cursor::Pointer)
                    .on_press(run(homepage)),
            )
            .child(text(vm.version, small, P::option_hint()));
        let entries = col()
            .key("main-menu-body")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .pt(SKIP)
            .scroll(ScrollSpec::default())
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .shrink_by(0.0)
                    .children(rows)
                    .child(foot),
            );
        let curve: Anim = Curve::tween(TURN, Easing::cubic(0.0, 0.55, 0.45, 1.0)).into();
        let menu = col()
            .key("main-menu")
            .w(WIDTH)
            .h_full()
            .fill(P::surface())
            .child(cover)
            .child(entries)
            .modal(true, |app: &mut Self| app.dispatch(Action::CloseOverlay))
            .transition(Transition::offset(-WIDTH, 0.0))
            .transition_motion(curve, curve);
        let over = el()
            .key("main-menu-layer")
            .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
            .fill(P::dim())
            .transition(Transition::opacity())
            .transition_motion(curve, curve);
        Some(over.child(menu))
    }
}

#[cfg(test)]
mod tests;
