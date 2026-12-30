//! A cloud of dots in the place of something hidden, which come, drift and go.

use rune::{Beat, Color, Easing, El, Sequence, Shape, canvas, el};

#[cfg(test)]
mod tests;

/// Dots for each square pixel of a layer: with all layers as many as Telegram Desktop shows
/// (`DefaultDescriptorText` of `spoiler_mess.cpp`).
const DENSITY: f32 = 0.05;
/// The most dots of a layer, whatever its size.
const MOST: f32 = 4000.0;
/// Seconds a dot lives.
const LIFE: f64 = 0.6;
/// How far it drifts until it is gone.
const DRIFT: f32 = 3.0;

/// The life of the dots of a layer that drift to `x`, `y`. It begins in its middle, for that is
/// what is shown where nothing is to move.
const fn life(x: f32, y: f32) -> [Beat; 5] {
    const LINE: Easing = Easing::LINEAR;
    let third = LIFE / 3.0;
    let half = LIFE / 2.0;
    [
        Beat::new(0.0),
        Beat::new(half - third)
            .translate(x / 3.0, y / 3.0)
            .easing(LINE),
        Beat::new(half).opacity(0.0).translate(x, y).easing(LINE),
        Beat::new(half + 0.001)
            .opacity(0.0)
            .translate(-x, -y)
            .easing(LINE),
        Beat::new(LIFE).easing(LINE),
    ]
}

/// The lives of the layers' dots.
const LAYERS: [&[Beat]; 5] = [
    &life(DRIFT, DRIFT * 0.4),
    &life(-DRIFT * 0.6, DRIFT * 0.8),
    &life(DRIFT * 0.2, -DRIFT),
    &life(-DRIFT, -DRIFT * 0.3),
    &life(DRIFT * 0.7, -DRIFT * 0.7),
];

/// A cloud in `color`, `width` and `height` large. It takes no part in presses, and stands
/// still when the system is asked for less motion.
pub fn dust(width: f32, height: f32, color: Color) -> El {
    let layers = LAYERS.iter().enumerate().map(|(at, life)| {
        let delay = at as f64 * LIFE / LAYERS.len() as f64;
        canvas(dots(width, height, at as u32, color))
            .size(width, height)
            .absolute(0.0, 0.0)
            .sequence(Sequence::new(life).delay(delay).repeating().fps(30.0))
    });
    el().size(width, height)
        .clip_rounded(0.0)
        .inert()
        .a11y_hidden()
        .children(layers)
}

/// The dots of the layer `seed`, the same each time.
fn dots(width: f32, height: f32, seed: u32, color: Color) -> Shape {
    let mut last = seed.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    // The generator of Numerical Recipes: its high bits are random enough to look at
    let mut next = |below: f32| {
        last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (last >> 16) as f32 / 65_536.0 * below
    };
    let count = (width * height * DENSITY).clamp(0.0, MOST) as usize;
    let drawn = Shape::with_capacity(count);
    (0..count).fold(drawn, |drawn, _| {
        let size = 1.2 + next(0.6);
        let at = [next(width), next(height), size, size];
        drawn.rounded_rect(at, size / 2.0, color)
    })
}
