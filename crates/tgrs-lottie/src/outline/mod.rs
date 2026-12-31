//! Outlines: what a shape is before it is filled or drawn around.

use tiny_skia::{PathBuilder, Point, Transform};

use crate::value::{Curve, Mix};

#[cfg(test)]
mod tests;

/// How far the control points of a quarter of a circle are from its ends, by its radius.
const ROUND: f32 = 0.552_284_8;

/// One line without a break, of curves that each start where the last one ends.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Outline {
    pub(crate) start: Point,
    /// The two control points and the end of each.
    pub(crate) curves: Vec<[Point; 3]>,
    /// Whether its end is joined to its start.
    pub(crate) closed: bool,
}

impl Mix for Outline {
    /// With fewer curves on one side, only as many as both have.
    fn mix(&self, other: &Self, t: f32) -> Self {
        Self {
            start: self.start.mix(&other.start, t),
            curves: self
                .curves
                .iter()
                .zip(&other.curves)
                .map(|(a, b)| std::array::from_fn(|i| a[i].mix(&b[i], t)))
                .collect(),
            closed: self.closed,
        }
    }
}

impl Outline {
    /// A rectangle around `center` with round corners; `backwards` is the direction in which
    /// a trimmed path runs.
    pub(crate) fn rectangle(center: Point, size: Point, radius: f32, backwards: bool) -> Self {
        let half = Point::from_xy(size.x / 2.0, size.y / 2.0);
        let r = radius.clamp(0.0, half.x.abs().min(half.y.abs()));
        let at = |x: f32, y: f32| Point::from_xy(center.x + x, center.y + y);
        let inner = r * (1.0 - ROUND);
        // From the right end of the top corner downwards, a side and a corner each
        let (w, h) = (half.x, half.y);
        let mut outline = Self {
            start: at(w, -h + r),
            curves: Vec::with_capacity(8),
            closed: true,
        };
        for (side, out, into, corner) in [
            (
                at(w, h - r),
                at(w, h - inner),
                at(w - inner, h),
                at(w - r, h),
            ),
            (
                at(-w + r, h),
                at(-w + inner, h),
                at(-w, h - inner),
                at(-w, h - r),
            ),
            (
                at(-w, -h + r),
                at(-w, -h + inner),
                at(-w + inner, -h),
                at(-w + r, -h),
            ),
            (
                at(w - r, -h),
                at(w - inner, -h),
                at(w, -h + inner),
                at(w, -h + r),
            ),
        ] {
            outline.line_to(side);
            if r > 0.0 {
                outline.curves.push([out, into, corner]);
            }
        }
        outline.in_direction(backwards)
    }

    /// An ellipse around `center`, from its top.
    pub(crate) fn ellipse(center: Point, size: Point, backwards: bool) -> Self {
        let (w, h) = (size.x / 2.0, size.y / 2.0);
        let at = |x: f32, y: f32| Point::from_xy(center.x + x * w, center.y + y * h);
        Self {
            start: at(0.0, -1.0),
            curves: vec![
                [at(ROUND, -1.0), at(1.0, -ROUND), at(1.0, 0.0)],
                [at(1.0, ROUND), at(ROUND, 1.0), at(0.0, 1.0)],
                [at(-ROUND, 1.0), at(-1.0, ROUND), at(-1.0, 0.0)],
                [at(-1.0, -ROUND), at(-ROUND, -1.0), at(0.0, -1.0)],
            ],
            closed: true,
        }
        .in_direction(backwards)
    }

    fn line_to(&mut self, to: Point) {
        let from = self.curves.last().map_or(self.start, |curve| curve[2]);
        self.curves.push([from, to, to]);
    }

    fn in_direction(self, backwards: bool) -> Self {
        if !backwards {
            return self;
        }
        let mut curves: Vec<Curve> = self.parts().collect();
        curves.reverse();
        Self {
            start: self.start,
            curves: curves.iter().map(|c| [c.into, c.out, c.from]).collect(),
            closed: self.closed,
        }
    }

    /// Its curves with where each starts.
    fn parts(&self) -> impl Iterator<Item = Curve> {
        let mut from = self.start;
        self.curves.iter().map(move |&[out, into, to]| {
            let curve = Curve {
                from,
                out,
                into,
                to,
            };
            from = to;
            curve
        })
    }

    /// How long it is.
    pub(crate) fn length(&self) -> f32 {
        self.parts().map(Curve::length).sum()
    }

    /// What of it lies between two parts of its length, 0 to 1.
    pub(crate) fn between(&self, start: f32, end: f32) -> Option<Self> {
        if start <= 0.0 && end >= 1.0 {
            return Some(self.clone());
        }
        let whole = self.length();
        let (start, end) = (start * whole, end * whole);
        let mut cut: Option<Self> = None;
        let mut passed = 0.0;
        for curve in self.parts() {
            let length = curve.length();
            let (from, to) = ((start - passed).max(0.0), (end - passed).min(length));
            passed += length;
            if to <= from {
                continue;
            }
            let piece = if from <= 0.0 && to >= length {
                curve
            } else {
                curve.between(from / length, to / length)
            };
            cut.get_or_insert_with(|| Self {
                start: piece.from,
                ..Self::default()
            })
            .curves
            .push([piece.out, piece.into, piece.to]);
        }
        cut
    }

    /// Adds it to a path of `tiny-skia`, moved by `matrix`.
    pub(crate) fn add_to(&self, path: &mut PathBuilder, matrix: Transform) {
        let map = |point: Point| {
            let mut point = [point];
            matrix.map_points(&mut point);
            point[0]
        };
        if self.curves.is_empty() {
            return;
        }
        let start = map(self.start);
        path.move_to(start.x, start.y);
        for curve in self.parts() {
            let to = map(curve.to);
            if curve.is_line() {
                path.line_to(to.x, to.y);
            } else {
                let (out, into) = (map(curve.out), map(curve.into));
                path.cubic_to(out.x, out.y, into.x, into.y, to.x, to.y);
            }
        }
        if self.closed {
            path.close();
        }
    }
}
