//! A cloud of dots in the place of something hidden, which come, drift and go.

use std::time::Duration;

use xilem::{
    Color,
    masonry::{
        imaging::Painter,
        kurbo::{BezPath, Rect, Shape, Size, Vec2},
    },
};

#[cfg(test)]
mod tests;

/// Dots for each square pixel of a layer: with all layers as many as Telegram Desktop shows
/// (`DefaultDescriptorText` of `spoiler_mess.cpp`).
const DENSITY: f64 = 0.05;
/// The most dots of a layer, whatever its size.
const MOST: f64 = 1000.0;
/// Seconds a dot lives.
const LIFE: f64 = 0.6;
/// How far it drifts until it is gone.
const DRIFT: f64 = 3.0;
/// Where the dots of each layer drift to, as a part of that.
const LAYERS: [Vec2; 5] = [
    Vec2::new(1.0, 0.4),
    Vec2::new(-0.6, 0.8),
    Vec2::new(0.2, -1.0),
    Vec2::new(-1.0, -0.3),
    Vec2::new(0.7, -0.7),
];
/// Between two pictures of a cloud. Each draws the window anew: it can't be every frame.
pub(super) const STEP: Duration = Duration::from_millis(50);

/// How well the dots of a layer are seen in the part `at` of their life, and how much of their
/// way they are from their middle.
fn life(at: f64) -> (f64, f64) {
    const HALF: f64 = 0.5;
    const THIRD: f64 = 1.0 / 3.0;
    let fading = (at - HALF * THIRD) / (HALF - HALF * THIRD);
    if at < HALF * THIRD {
        (1.0, at / HALF)
    } else if at < HALF {
        (1.0 - fading, THIRD + fading * (1.0 - THIRD))
    } else {
        let coming = (at - HALF) / HALF;
        (coming, coming - 1.0)
    }
}

/// The dots of the layer `seed` over a space as large as `size`, the same each time.
fn dots(size: Size, seed: u32) -> impl Iterator<Item = Rect> {
    /// As much of a pixel as a round dot covers.
    const ROUND: f64 = 0.886;

    let mut last = seed.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    // The generator of Numerical Recipes: its high bits are random enough to look at
    let mut next = move |below: f64| {
        last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        f64::from(last >> 16) / 65_536.0 * below
    };
    let count = (size.area() * DENSITY).clamp(0.0, MOST) as usize;
    (0..count).map(move |_| {
        let corner = (next(size.width), next(size.height));
        let side = (1.2 + next(0.6)) * ROUND;
        Rect::from_origin_size(corner, (side, side))
    })
}

/// Draws a cloud in `color` over `place`, as it is after so many `steps`.
pub(super) fn paint(place: Rect, color: Color, steps: u32, painter: &mut Painter<'_>) {
    let now = f64::from(steps) * STEP.as_secs_f64() / LIFE;
    painter.push_fill_clip(place);
    for (at, drift) in LAYERS.into_iter().enumerate() {
        let (seen, way) = life((now + at as f64 / LAYERS.len() as f64).fract());
        let from = place.origin().to_vec2() + drift * way * DRIFT;
        // All of a layer at once: they are too many to be drawn one by one
        let mut layer = BezPath::new();
        for dot in dots(place.size(), at as u32) {
            layer.extend((dot + from).path_elements(0.1));
        }
        let color = color.multiply_alpha(seen as f32);
        painter.fill(layer, color).draw();
    }
    painter.pop_clip();
}
