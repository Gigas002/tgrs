//! The ring of Telegram Desktop (`InfiniteRadialAnimation`), which grows at its front and then
//! shrinks at its end while it turns once a second.

use std::f64::consts::PI;

#[cfg(test)]
mod tests;

/// Seconds it takes to grow and to shrink again.
const BREATH: f64 = 3.0;
/// How much of the ring there is at least and at most.
const ARCS: [f64; 2] = [0.0625, 0.75];
/// Seconds after which it is as at first: 16 breaths, each 11/16 of a turn ahead of the last.
pub const PERIOD: f64 = 16.0 * BREATH;

/// Where it begins after so many `seconds`, and how much of the ring there is, both in turns.
pub fn arc(seconds: f64) -> [f64; 2] {
    /// When it begins to grow and to shrink, and how long that takes, as parts of a breath.
    const GROWS: f64 = 1.0 / 6.0;
    const SHRINKS: f64 = 2.0 / 3.0;
    const TAKES: f64 = 1.0 / 3.0;

    let [least, most] = ARCS;
    let (breaths, part) = ((seconds / BREATH).floor(), (seconds / BREATH).fract());
    // Half a wave of a sine
    let done = |from: f64| (1.0 - (PI * ((part - from) / TAKES).clamp(0.0, 1.0)).cos()) / 2.0;
    let (grown, shrunk) = (done(GROWS), done(SHRINKS));
    let ahead = (breaths + shrunk) * (most - least);
    [
        (seconds + ahead).fract(),
        least + (grown - shrunk) * (most - least),
    ]
}
