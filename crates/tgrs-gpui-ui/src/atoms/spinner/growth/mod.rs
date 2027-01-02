//! How the ring of something that is loaded grows when there is more of that.

use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// How long it grows: half of the way in 350 ms, as in Telegram Desktop (`RadialAnimation`), and
/// ever slower.
const GROWS: Duration = Duration::from_millis(1700);

/// How much there was of something, and how much there is.
#[derive(Debug, Clone, Copy)]
pub struct Growth {
    from: f32,
    to: f32,
    since: Instant,
}

impl Growth {
    /// A `part` of it is there at first.
    pub fn new(part: f32, now: Instant) -> Self {
        Self {
            from: part,
            to: part,
            since: now,
        }
    }

    /// A `part` of it is there `now`.
    pub fn follow(&mut self, part: f32, now: Instant) {
        if part != self.to {
            (self.from, self.to, self.since) = (self.shown(now), part, now);
        }
    }

    /// How much of it is to be seen `now`.
    pub fn shown(&self, now: Instant) -> f32 {
        let left = 1.0 - (now - self.since).div_duration_f32(GROWS).min(1.0);
        self.to + (self.from - self.to) * left.powi(3)
    }

    /// That changes.
    pub fn is_growing(&self, now: Instant) -> bool {
        self.from != self.to && now - self.since < GROWS
    }
}
