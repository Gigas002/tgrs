//! The message under the pointer, which has buttons at its corners then: when they come and go is
//! as in Telegram Desktop's `Reactions::Manager` and `ReplyButton::Manager`.

use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// How long the pointer is over a message until that can be reacted to.
const COMES: Duration = Duration::from_millis(300);
/// How long the buttons stay after the pointer has left the message.
const STAYS: Duration = Duration::from_millis(300);
/// The same after it has left the reactions to choose from: time to get back to them, or to the
/// message.
const CLOSES: Duration = Duration::from_millis(50);

/// A part of a message that the pointer comes over and leaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spot {
    /// Its bubble.
    Bubble,
    /// The button to react at its corner, and the reactions to choose from that it becomes.
    Reactions,
}

/// Which message the pointer is over, or was until just now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Pointed {
    message: Option<i64>,
    on_bubble: bool,
    on_reactions: bool,
    /// It was there for long enough.
    reacts: bool,
    /// When it is, or else when the buttons go.
    changes: Option<Instant>,
}

impl Pointed {
    /// The pointer came over this spot of a message at `now`, or left it. What comes and what is
    /// left can be told in any order.
    pub(super) fn tell(&mut self, message_id: i64, spot: Spot, is_over: bool, now: Instant) {
        if self.message != Some(message_id) {
            if !is_over {
                return;
            }
            *self = Self {
                message: Some(message_id),
                ..Self::default()
            };
        }
        match spot {
            Spot::Bubble => self.on_bubble = is_over,
            Spot::Reactions => self.on_reactions = is_over,
        }
        self.reacts |= self.on_reactions;
        self.changes = if self.on_bubble || self.on_reactions {
            (!self.reacts).then(|| self.changes.unwrap_or(now + COMES))
        } else if spot == Spot::Reactions {
            Some(now + CLOSES)
        } else {
            Some(now + STAYS)
        };
    }

    /// When something changes although the pointer doesn't move.
    pub(super) const fn next_change(&self) -> Option<Instant> {
        self.changes
    }

    /// It is `now`.
    pub(super) fn time_passed(&mut self, now: Instant) {
        if self.changes.take_if(|at| *at <= now).is_none() {
            return;
        }
        if self.on_bubble {
            self.reacts = true;
        } else {
            *self = Self::default();
        }
    }

    /// The message that has the buttons.
    pub const fn message(&self) -> Option<i64> {
        self.message
    }

    /// The pointer is over this message, or its reactions.
    pub fn is_over(&self, message_id: i64) -> bool {
        self.message == Some(message_id) && (self.on_bubble || self.on_reactions)
    }

    /// The buttons at the corners of this message are there: that to reply, that to react, and the
    /// reactions to choose from in place of that.
    pub fn buttons(&self, message_id: i64) -> [bool; 3] {
        let is_it = self.message == Some(message_id);
        [is_it, is_it && self.reacts, is_it && self.on_reactions]
    }
}

/// The reactions to choose from open up from the button that is at these heights, and not down, in
/// a list of messages between those, if they are this much higher than that.
pub fn opens_up([top, bottom]: [f32; 2], [list_top, list_bottom]: [f32; 2], more: f32) -> bool {
    top - more >= list_top || bottom + more > list_bottom
}
