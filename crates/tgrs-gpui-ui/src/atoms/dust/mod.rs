//! A cloud of dots in the place of something hidden, which come, drift and go.

use std::{
    cell::Cell,
    sync::LazyLock,
    time::{Duration, Instant},
};

use gpui::{App, Bounds, Pixels, Rgba, Window, fill, point, px, size};

use crate::tokens::faded;

#[cfg(test)]
mod tests;

/// Dots for each square pixel of a layer: with all layers as many as Telegram Desktop shows
/// (`DefaultDescriptorText` of `spoiler_mess.cpp`).
const DENSITY: f32 = 0.05;
/// The most dots of a layer, whatever its size.
const MOST: f32 = 1000.0;
/// Seconds a dot lives.
const LIFE: f32 = 0.6;
/// How far it drifts until it is gone.
const DRIFT: f32 = 3.0;
/// Where the dots of each layer drift to, as a part of that.
const LAYERS: [[f32; 2]; 5] = [
    [1.0, 0.4],
    [-0.6, 0.8],
    [0.2, -1.0],
    [-1.0, -0.3],
    [0.7, -0.7],
];
/// Between two pictures of a cloud. Each draws the window anew: it can't be every frame.
const STEP: Duration = Duration::from_millis(50);

/// How well the dots of a layer are seen in the part `at` of their life, and how much of their
/// way they are from their middle.
fn life(at: f32) -> (f32, f32) {
    const HALF: f32 = 0.5;
    const THIRD: f32 = 1.0 / 3.0;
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

/// The dots of the layer `seed` over a space `width` and `height` large, the same each time: a
/// left, a top and a size.
fn dots(width: f32, height: f32, seed: u32) -> impl Iterator<Item = [f32; 3]> {
    let mut last = seed.wrapping_mul(0x9e37_79b9) ^ 0x5bd1_e995;
    // The generator of Numerical Recipes: its high bits are random enough to look at
    let mut next = move |below: f32| {
        last = last.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (last >> 16) as f32 / 65_536.0 * below
    };
    let count = (width * height * DENSITY).clamp(0.0, MOST) as usize;
    (0..count).map(move |_| [next(width), next(height), 1.2 + next(0.6)])
}

/// Draws a cloud in `color` over `place`, and sees to it that it moves, unless less motion is
/// asked for.
pub(super) fn paint(place: Bounds<Pixels>, color: Rgba, window: &mut Window, cx: &mut App) {
    static START: LazyLock<Instant> = LazyLock::new(Instant::now);

    let still = cx.reduce_motion();
    let now = if still {
        0.0
    } else {
        START.elapsed().as_secs_f32() / LIFE
    };
    let (width, height) = (f32::from(place.size.width), f32::from(place.size.height));
    let mask = gpui::ContentMask { bounds: place };
    window.with_content_mask(Some(mask), |window| {
        for (at, [x, y]) in LAYERS.into_iter().enumerate() {
            let (seen, way) = life((now + at as f32 / LAYERS.len() as f32).fract());
            let color = faded(color, seen);
            let drift = place.origin + point(px(x * way * DRIFT), px(y * way * DRIFT));
            for [left, top, side] in dots(width, height, at as u32) {
                let dot = Bounds::new(drift + point(px(left), px(top)), size(px(side), px(side)));
                window.paint_quad(fill(dot, color).corner_radii(px(side / 2.0)));
            }
        }
    });
    if !still {
        draw_again(window, cx);
    }
}

/// Draws the view that is drawn now once more after a [`STEP`], however many clouds ask for it.
fn draw_again(window: &Window, cx: &mut App) {
    thread_local! {
        static AWAITED: Cell<bool> = const { Cell::new(false) };
    }

    if AWAITED.replace(true) {
        return;
    }
    let view = window.current_view();
    cx.spawn(async move |cx| {
        cx.background_executor().timer(STEP).await;
        AWAITED.set(false);
        cx.update(|cx| cx.notify(view));
    })
    .detach();
}
