//! What of a circle is in a button, as GPUI draws only in rectangles.

use std::f32::consts::{FRAC_PI_2, TAU};

#[cfg(test)]
mod tests;

/// In how many lines a circle, and a corner, is drawn.
const CIRCLE: u16 = 128;
const CORNER: u16 = 10;

/// A point, to the right and down.
pub type At = [f32; 2];

/// The outline of a button of this `size`, clockwise, with its `corners` as round as this: from
/// that at the top left, clockwise.
pub fn rounded([width, height]: At, corners: [f32; 4]) -> Vec<At> {
    let most = width.min(height) / 2.0;
    let middles = [[0.0, 0.0], [width, 0.0], [width, height], [0.0, height]];
    let inwards = [[1.0, 1.0], [-1.0, 1.0], [-1.0, -1.0], [1.0, -1.0]];
    let mut outline = Vec::with_capacity(4 * usize::from(CORNER + 1));
    // The first corner begins at the left
    let mut began = 2.0 * FRAC_PI_2;
    for ((corner, inwards), radius) in middles.into_iter().zip(inwards).zip(corners) {
        let radius = radius.clamp(0.0, most);
        if radius == 0.0 {
            outline.push(corner);
        } else {
            let middle = [0, 1].map(|at| corner[at] + inwards[at] * radius);
            let turned = (0..=CORNER).map(|at| f32::from(at) / f32::from(CORNER));
            outline.extend(turned.map(|part| on(middle, radius, began + part * FRAC_PI_2)));
        }
        began += FRAC_PI_2;
    }
    outline
}

/// The outline of a circle, clockwise.
pub fn circle(middle: At, radius: f32) -> Vec<At> {
    let turned = (0..CIRCLE).map(|at| f32::from(at) / f32::from(CIRCLE) * TAU);
    turned.map(|angle| on(middle, radius, angle)).collect()
}

fn on([x, y]: At, radius: f32, angle: f32) -> At {
    [x + radius * angle.cos(), y + radius * angle.sin()]
}

/// What of `shape` is in `within`; neither has a dent, and both go clockwise.
pub fn cut(shape: Vec<At>, within: &[At]) -> Vec<At> {
    let ends = within.iter().cycle().skip(1);
    within.iter().zip(ends).fold(shape, |shape, (from, to)| {
        // Above 0 on the right of the line, which is in there
        let inside =
            |[x, y]: At| (to[0] - from[0]) * (y - from[1]) - (to[1] - from[1]) * (x - from[0]);
        let mut left = Vec::with_capacity(shape.len() + 1);
        for (at, &end) in shape.iter().enumerate() {
            let start = shape[at.checked_sub(1).unwrap_or(shape.len() - 1)];
            let (before, after) = (inside(start), inside(end));
            if (before < 0.0) != (after < 0.0) {
                let part = before / (before - after);
                left.push([0, 1].map(|at| start[at] + part * (end[at] - start[at])));
            }
            if after >= 0.0 {
                left.push(end);
            }
        }
        left
    })
}
