//! What presses leave in a button, and how much of that is seen when.

use std::time::{Duration, Instant};

#[cfg(test)]
mod tests;

/// How long a wave takes to go over the button.
const GROWS: Duration = Duration::from_millis(650);
/// How long it is seen once the button isn't pressed any more.
const FADES: Duration = Duration::from_millis(200);

#[derive(Debug, Clone, Copy)]
struct Wave {
    from: [f32; 2],
    since: Instant,
    fading: Option<Instant>,
}

/// A wave as it is seen at some time.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Seen {
    /// Where the button was pressed.
    pub from: [f32; 2],
    /// How much of its way it went, from 0 to 1.
    pub grown: f32,
    /// How much of it is left, from 1 to 0.
    pub left: f32,
}

/// The waves in a button: that of the last press, and those before it that are still seen.
#[derive(Debug, Default)]
pub struct Waves(Vec<Wave>);

impl Waves {
    /// The button is pressed there `now`.
    pub fn press(&mut self, from: [f32; 2], now: Instant) {
        self.release(now);
        self.0.retain(|wave| wave.left(now) > 0.0);
        self.0.push(Wave {
            from,
            since: now,
            fading: None,
        });
    }

    /// It isn't any more; whether it was.
    pub fn release(&mut self, now: Instant) -> bool {
        let pressed = self.0.iter_mut().filter(|wave| wave.fading.is_none());
        pressed.map(|wave| wave.fading = Some(now)).count() > 0
    }

    /// Those that are seen `now`, the last over the others; with `less_motion` only that of a
    /// button that is still pressed, and all of it at once.
    pub fn seen(&self, now: Instant, less_motion: bool) -> impl Iterator<Item = Seen> {
        let waves = self.0.iter().map(move |wave| match less_motion {
            true => Seen {
                from: wave.from,
                grown: 1.0,
                left: if wave.fading.is_some() { 0.0 } else { 1.0 },
            },
            false => Seen {
                from: wave.from,
                grown: wave.grown(now),
                left: wave.left(now),
            },
        });
        waves.filter(|wave| wave.left > 0.0)
    }
}

impl Wave {
    /// Fast at first, as in Telegram Desktop (`anim::easeOutQuint`).
    fn grown(&self, now: Instant) -> f32 {
        let rest = 1.0 - (now - self.since).div_duration_f32(GROWS).min(1.0);
        1.0 - rest.powi(5)
    }

    fn left(&self, now: Instant) -> f32 {
        let gone = |since: Instant| (now - since).div_duration_f32(FADES).min(1.0);
        1.0 - self.fading.map_or(0.0, gone)
    }
}

impl Seen {
    /// It is another one a little later.
    pub fn is_moving(&self) -> bool {
        self.grown < 1.0 || self.left < 1.0
    }
}
