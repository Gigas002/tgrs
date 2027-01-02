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

/// How long the bar for selected messages needs, a button over the corner, and a mark; one at a
/// corner of a message, and the reactions to choose from that one of those opens to.
const BAR: Duration = Duration::from_millis(200);
const BUTTON: Duration = Duration::from_millis(150);
const MARK: Duration = Duration::from_millis(120);
const AT_MESSAGE: Duration = Duration::from_millis(120);
const OPENING: Duration = Duration::from_millis(300);

/// What is only there at times in the open chat.
#[derive(Debug, Clone, Default)]
pub struct Sliding {
    chat: i64,
    bar: Presence<SelectionBarVm>,
    marks: Presence<()>,
    /// The buttons over the corner, the lowest first.
    corner: [Presence<CornerButtonVm>; 3],
    /// The buttons at the corners of the message under the pointer, and of those it was over until
    /// just now.
    pointed: Vec<(i64, [Presence<()>; 3])>,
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
        let pointed = vm.map(|vm| vm.pointed).unwrap_or_default();
        let is_new = |id: &i64| self.pointed.iter().all(|(known, _)| known != id);
        if let Some(id) = pointed.message().filter(is_new) {
            self.pointed.push((id, Default::default()));
        }
        for (id, buttons) in &mut self.pointed {
            let now = pointed.buttons(*id).into_iter();
            let now = now.zip([AT_MESSAGE, AT_MESSAGE, OPENING]);
            for (button, (is_there, whole)) in buttons.iter_mut().zip(now) {
                button.follow(is_there.then_some(()), at, takes(whole));
            }
        }
        self.pointed.retain(|(id, buttons)| {
            let is_seen = buttons.iter().any(|button| button.shown().is_some());
            is_seen || pointed.message() == Some(*id)
        });
    }

    /// Something is on its way: it has to be drawn again.
    pub fn is_moving(&self) -> bool {
        let corner = self.corner.iter().any(Presence::is_moving);
        let mut pointed = self.pointed.iter().flat_map(|(_, buttons)| buttons);
        let pointed = pointed.any(Presence::is_moving);
        corner || pointed || self.bar.is_moving() || self.marks.is_moving()
    }

    /// The bar for the selected messages, and how much of its height it is over its place. What
    /// it takes the place of is right under it.
    pub fn bar(&self) -> Option<(&SelectionBarVm, f32)> {
        let (bar, _) = self.bar.shown()?;
        Some((bar, 1.0 - swiftly(&self.bar)))
    }

    /// The messages that have buttons at their corners, or had some until just now.
    pub fn pointed(&self) -> impl Iterator<Item = i64> {
        self.pointed.iter().map(|(id, _)| *id)
    }

    /// How much there is of each of the buttons at the corners of `m`, from 0 to 1, as
    /// [`Corners::now`] has them.
    ///
    /// [`Corners::now`]: crate::session::view_model::message::beside::Corners::now
    pub fn corners(&self, m: &MessageVm) -> [f32; 3] {
        let of_message = self.pointed.iter().find(|(id, _)| *id == m.id);
        let Some((_, [reply, react, open])) = of_message else {
            return [0.0; 3];
        };
        let part = |can_be: bool, part: f32| if can_be { part } else { 0.0 };
        let of = |button: &Presence<()>| button.shown().map_or(0.0, |(_, part)| part);
        [
            part(m.corners.reply, of(reply)),
            part(m.corners.react, of(react)),
            part(m.corners.react, swiftly(open)),
        ]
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

/// How much of it has come, as quick at first whether it comes or goes.
fn swiftly<T>(moves: &Presence<T>) -> f32 {
    let part = moves.shown().map_or(0.0, |(_, part)| part);
    if moves.is_there() {
        swift(part)
    } else {
        1.0 - swift(1.0 - part)
    }
}

/// `easeOutCirc`.
fn swift(part: f32) -> f32 {
    (1.0 - (part - 1.0).powi(2)).max(0.0).sqrt()
}
