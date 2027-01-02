//! One page of signing in takes the place of another by and by.

use std::time::Instant;

use gpui::{App, Window};
use tgrs_app::{
    session::{Action, auth::turn, view_model::auth::AuthVm},
    theme::{motion::Pages, sign_in::Layout},
};
use tgrs_gpui_ui::molecules::pages::{TURN, Turn};

use crate::app::TelegramApp;

/// Two pages, one of which goes.
#[derive(Debug)]
pub(crate) struct Turning {
    turn: Turn,
    since: Instant,
    /// The one that goes, unless something is typed in it: what was there is gone already.
    before: Option<AuthVm>,
}

/// How far the page that comes is.
pub(super) struct Turned {
    pub(super) turn: Turn,
    /// How much of the time has passed, from 0 to 1.
    pub(super) part: f32,
    /// The page before it.
    pub(super) before: Option<AuthVm>,
}

impl TelegramApp {
    /// The page that there is before `action`, and whether that goes back from it, if pages turn.
    pub(crate) fn page_before(&self, action: &Action) -> Option<(AuthVm, bool)> {
        let theme = &self.settings.theme;
        let turns = theme.motion.pages == Pages::Slide && theme.sign_in.layout == Layout::Page;
        let goes_back = matches!(action, Action::AuthBack);
        (turns && !self.session.auth.is_ready()).then(|| (self.session.auth_vm(), goes_back))
    }

    /// The page there is now takes the place of the one `before`, if it is another.
    pub(crate) fn turn_page(&mut self, before: Option<(AuthVm, bool)>, cx: &App) {
        let Some((before, goes_back)) = before.filter(|_| !cx.reduce_motion()) else {
            return;
        };
        let after = self.session.auth.step();
        let has_cover = self.settings.theme.sign_in.cover;
        let Some(way) = turn::Turn::between(before.step, after, goes_back, has_cover) else {
            return;
        };
        self.turning = Some(Turning {
            turn: match way {
                turn::Turn::Ahead => Turn::Ahead,
                turn::Turn::Back => Turn::Back,
                turn::Turn::Uncover => Turn::Uncover,
                turn::Turn::Cover => Turn::Cover,
            },
            since: Instant::now(),
            before: Some(before).filter(|before| !before.show_input),
        });
    }

    /// How far the pages are that turn.
    pub(super) fn turned(&mut self, window: &Window) -> Option<Turned> {
        let Turning {
            turn,
            since,
            before,
        } = self.turning.as_ref()?;
        let part = since.elapsed().as_secs_f32() / TURN.as_secs_f32();
        if part >= 1.0 {
            self.turning = None;
            return None;
        }
        window.request_animation_frame();
        Some(Turned {
            turn: *turn,
            part,
            before: before.clone(),
        })
    }
}
