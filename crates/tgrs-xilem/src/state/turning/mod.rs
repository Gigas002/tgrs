//! One page of signing in takes the place of another by and by.

use tgrs_app::{
    session::{Action, auth::turn, view_model::auth::AuthVm},
    theme::{motion::Pages, sign_in::Layout},
};
use tgrs_xilem_ui::molecules::pages::{Turn, Turning};

use super::AppState;

/// The pages of signing in that turn.
#[derive(Debug, Default)]
pub struct Turned {
    /// How they do, and for how many times they have; `None` while they don't.
    pub now: Option<Turning>,
    /// The one that goes up or down. To a side it goes at once: what hides the other one would cut
    /// it off. So does one that something is typed in, which is gone from there already.
    pub before: Option<AuthVm>,
    times: u32,
}

impl Turned {
    /// They have turned for so many `times`.
    pub fn end(&mut self, times: u32) {
        if times == self.times {
            (self.now, self.before) = (None, None);
        }
    }
}

impl AppState {
    /// The page that there is before `action`, and whether that goes back from it, if pages turn.
    pub(super) fn page_before(&self, action: &Action) -> Option<(AuthVm, bool)> {
        let theme = &self.settings.theme;
        let turns = theme.motion.pages == Pages::Slide
            && theme.sign_in.layout == Layout::Page
            && !self.theme.motion.still
            && !self.session.auth.is_ready();
        turns.then(|| (self.session.auth_vm(), matches!(action, Action::AuthBack)))
    }

    /// The page there is now takes the place of the one `before`, if it is another.
    pub(super) fn turn_page(&mut self, before: Option<(AuthVm, bool)>) {
        let Some((before, goes_back)) = before else {
            return;
        };
        let after = self.session.auth.step();
        let has_cover = self.settings.theme.sign_in.cover;
        let Some(way) = turn::Turn::between(before.step, after, goes_back, has_cover) else {
            return;
        };
        let turn = match way {
            turn::Turn::Ahead => Turn::Ahead,
            turn::Turn::Back => Turn::Back,
            turn::Turn::Uncover => Turn::Uncover,
            turn::Turn::Cover => Turn::Cover,
        };
        let upright = matches!(turn, Turn::Uncover | Turn::Cover);
        let times = self.turned.times.wrapping_add(1);
        self.turned = Turned {
            now: Some(Turning { turn, times }),
            before: (upright && !before.show_input).then_some(before),
            times,
        };
    }
}
