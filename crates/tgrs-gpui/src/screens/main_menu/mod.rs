//! The main menu that comes from the left edge of the window (`[menus] main = "drawer"`), drawn
//! from the session's [`MainMenuVm`](tgrs_app::session::view_model::main_menu::MainMenuVm).
//! Its measures are those of Telegram Desktop's `window_main_menu.style`.

use std::time::Duration;

use gpui::{
    Animation, AnimationExt, AnyElement, Context, Div, MouseButton, Pixels, Role, deferred, div,
    prelude::*, px, quadratic,
};
use tgrs_app::{
    bridge::BackendCommand,
    session::{Action, view_model::main_menu::HOMEPAGE},
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::label::{line, text},
    molecules::option_row::{OptionRow, Place, option_row},
    tokens::{NightPalette as P, Typeface},
};

use super::overlays::face;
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
/// How long it takes to come.
const TURN: Duration = Duration::from_millis(200);

/// How far something is that slows down until it is there.
fn slowing(time: f32) -> f32 {
    1.0 - quadratic(1.0 - time)
}

impl TelegramApp {
    /// The main menu over the window, if the theme has it there and it is open; `corner` is the
    /// round one of the window at its left and bottom.
    pub(crate) fn render_main_menu(
        &self,
        corner: Pixels,
        cx: &Context<Self>,
    ) -> Option<AnyElement> {
        let vm = self.session.main_menu_vm()?;
        let small = || Typeface::scaled(13.0, 18.0);
        let place = |words: Div, top| {
            let words = words.absolute().left(px(WORDS)).right(px(WORDS));
            words.top(px(top))
        };
        let [x, y] = PICTURE_AT;
        let separator = || div().w_full().h(px(1.0)).flex_shrink_0().bg(P::border());
        let picture = face(&vm.me, PICTURE).absolute();
        let name = line(vm.me.name, small().bold(), P::option_text());
        let status = line(vm.me.status, small(), P::option_hint());
        let cover = div()
            .relative()
            .w_full()
            .h(px(COVER))
            .flex_shrink_0()
            .child(picture.left(px(x)).top(px(y)))
            .child(place(name, NAME))
            .child(place(status, STATUS))
            .child(separator().absolute().bottom_0());
        let rows = vm.rows.into_iter().enumerate().flat_map(|(at, entry)| {
            let option = OptionRow {
                icon: entry.icon.map(Icon::path),
                label: entry.title.into(),
                ..OptionRow::default()
            };
            let shown = option_row(("main-menu", at), option, Place::MENU);
            let shown = match entry.action {
                Some(action) => shown.on_click(run(action, cx)),
                None => shown,
            };
            let line = entry.divided.then(|| separator().my(px(SKIP)));
            let line = line.map(IntoElement::into_any_element);
            line.into_iter().chain([shown.into_any_element()])
        });
        let homepage = Action::Command(BackendCommand::OpenUrl(HOMEPAGE.to_owned()));
        let foot = div()
            .flex_1()
            .min_h(px(FOOT))
            .flex()
            .flex_col()
            .justify_end()
            .items_start()
            .pl(px(FOOT_LEFT))
            .pb(px(FOOT_BOTTOM))
            .gap(px(3.0))
            .child(
                text("tgrs", small().bold(), P::option_hint())
                    .id("homepage")
                    .role(Role::Link)
                    .cursor_pointer()
                    .on_click(run(homepage, cx)),
            )
            .child(text(vm.version, small(), P::option_hint()));
        let entries = div()
            .id("main-menu-body")
            .w_full()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .pt(px(SKIP))
            .children(rows)
            .child(foot);
        let menu = div()
            .absolute()
            .top_0()
            .bottom_0()
            .w(px(WIDTH))
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .bg(P::surface())
            .rounded_bl(corner)
            .flex()
            .flex_col()
            .child(cover)
            .child(entries);
        let close = cx.listener(|this, _, _, cx| this.dispatch(Action::CloseOverlay, cx));
        let over = div()
            .absolute()
            .inset_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, close)
            .bg(P::dim());
        let over = if cx.reduce_motion() {
            over.child(menu).into_any_element()
        } else {
            let come = || Animation::new(TURN).with_easing(slowing);
            let menu = menu.with_animation("main-menu-comes", come(), |menu, there| {
                menu.left(px(WIDTH * (there - 1.0)))
            });
            let over = over.child(menu);
            over.with_animation("main-menu-dims", come(), Styled::opacity)
                .into_any_element()
        };
        Some(deferred(over).priority(2).into_any_element())
    }
}

#[cfg(test)]
mod tests;
