//! What is only there at times in a chat, as it slides to its place and away from it as in
//! Telegram Desktop: for the GUIs whose toolkit moves nothing by itself.

use std::time::{Duration, Instant};

use super::{ChatVm, CornerButtonVm, MessageVm, SelectionBarVm};
use crate::{
    presence::Presence,
    theme::chat::{CornerButtons, Selection},
};

#[cfg(test)]
mod tests;

/// How long the bar for selected messages needs, a button over the corner, and a mark.
const BAR: Duration = Duration::from_millis(200);
const BUTTON: Duration = Duration::from_millis(150);
const MARK: Duration = Duration::from_millis(120);

/// What is only there at times in the open chat.
#[derive(Debug, Clone, Default)]
pub struct Sliding {
    chat: i64,
    bar: Presence<SelectionBarVm>,
    marks: Presence<()>,
    /// The buttons over the corner, the lowest first.
    corner: [Presence<CornerButtonVm>; 3],
}

/// Where a button over the corner is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CornerPlace {
    /// How much of its way is left, from 1, where it is out of sight, to 0. That of the lowest
    /// is from below, and that of the others from the side.
    pub left: f32,
    /// How many buttons are under it; one that comes or goes is a part of one.
    pub below: f32,
}

impl Sliding {
    /// The open chat is as `vm` says at `at`, if there is one. What has come or gone since the
    /// last time `slides`, or it does that at once; the buttons over the corner are as `look`
    /// says.
    pub fn follow(&mut self, vm: Option<&ChatVm>, look: CornerButtons, at: Instant, slides: bool) {
        let chat = vm.map_or(0, |vm| vm.header.chat_id);
        // Another chat isn't this one with something more
        let slides = slides && self.chat == chat;
        self.chat = chat;
        let takes = |whole| [if slides { whole } else { Duration::ZERO }; 2];
        let selection = vm.and_then(|vm| vm.selection.clone());
        self.marks
            .follow(selection.as_ref().map(|_| ()), at, takes(MARK));
        self.bar.follow(selection, at, takes(BAR));
        let buttons = vm.map(|vm| vm.corner.each(look)).unwrap_or_default();
        for (there, now) in self.corner.iter_mut().zip(buttons) {
            there.follow(now, at, takes(BUTTON));
        }
    }

    /// Something is on its way: it has to be drawn again.
    pub fn is_moving(&self) -> bool {
        let corner = self.corner.iter().any(Presence::is_moving);
        corner || self.bar.is_moving() || self.marks.is_moving()
    }

    /// The bar for the selected messages, and how much of its height it is over its place. What
    /// it takes the place of is right under it.
    pub fn bar(&self) -> Option<(&SelectionBarVm, f32)> {
        let (bar, part) = self.bar.shown()?;
        // It is as quick at first whether it comes or goes
        let over = if self.bar.is_there() {
            1.0 - swift(part)
        } else {
            swift(1.0 - part)
        };
        Some((bar, over))
    }

    /// How much of the marks beside messages has come, from 0 to 1.
    pub fn marks(&self) -> f32 {
        self.marks.shown().map_or(0.0, |(_, part)| part)
    }

    /// As [`MessageVm::check`] while the marks can still be seen: one that goes tells that `m`
    /// isn't selected.
    pub fn check(&self, m: &MessageVm, look: Selection) -> Option<bool> {
        let goes = look == Selection::Bubbles && self.marks() > 0.0;
        m.check(look).or(goes.then_some(false))
    }

    /// The buttons over the corner, from the lowest up.
    pub fn corner(&self) -> Vec<(CornerButtonVm, CornerPlace)> {
        let mut below = 0.0;
        let shown = self.corner.iter().filter_map(Presence::shown);
        let placed = shown.map(|(button, part)| {
            let place = CornerPlace {
                left: 1.0 - part,
                below,
            };
            below += part;
            (button.clone(), place)
        });
        placed.collect()
    }
}

/// `easeOutCirc`.
fn swift(part: f32) -> f32 {
    (1.0 - (part - 1.0).powi(2)).max(0.0).sqrt()
}
