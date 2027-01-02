//! What comes and goes by and by, for the GUIs whose toolkit moves nothing by itself.

use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// Something that comes by and by, and that can still be seen while it goes.
#[derive(Debug, Clone)]
pub struct Presence<T> {
    /// What is there, or was until now.
    shown: Option<T>,
    /// It is there, and isn't going.
    there: bool,
    /// How much of it has come, from 0 to 1.
    part: f32,
    /// When that was so.
    at: Option<Instant>,
}

impl<T> Default for Presence<T> {
    fn default() -> Self {
        Self {
            shown: None,
            there: false,
            part: 0.0,
            at: None,
        }
    }
}

impl<T> Presence<T> {
    /// `now` is there at `at`. To come and to go takes as long as `takes`; no time at all if that is
    /// zero.
    pub fn follow(&mut self, now: Option<T>, at: Instant, takes: [Duration; 2]) {
        let [comes, goes] = takes;
        if self.is_moving() {
            let passed = self.at.map_or(Duration::ZERO, |before| at - before);
            self.part += if self.there {
                share(passed, comes)
            } else {
                -share(passed, goes)
            };
        }
        self.at = Some(at);
        self.there = now.is_some();
        let (takes, end) = if self.there {
            (comes, 1.0)
        } else {
            (goes, 0.0)
        };
        self.part = if takes.is_zero() {
            end
        } else {
            self.part.clamp(0.0, 1.0)
        };
        if self.there || !self.is_moving() {
            self.shown = now;
        }
    }

    /// What can be seen, and how much of it has come, from 0 to 1.
    pub fn shown(&self) -> Option<(&T, f32)> {
        self.shown.as_ref().map(|shown| (shown, self.part))
    }

    /// It is there, and isn't going.
    pub fn is_there(&self) -> bool {
        self.there
    }

    /// It is coming or going: it has to be drawn again.
    pub fn is_moving(&self) -> bool {
        if self.there {
            self.part < 1.0
        } else {
            self.part > 0.0
        }
    }
}

/// The part of `whole` that has `passed`.
fn share(passed: Duration, whole: Duration) -> f32 {
    if whole.is_zero() {
        1.0
    } else {
        passed.as_secs_f32() / whole.as_secs_f32()
    }
}
