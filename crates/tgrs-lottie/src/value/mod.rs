//! Values that change with the frame: keys, what is between them, and their easing.

use tiny_skia::Point;

#[cfg(test)]
mod tests;

/// What can be between two others.
pub(crate) trait Mix: Clone {
    /// What is `t` of the way from `self` to `other`; easing may take `t` out of 0 to 1.
    fn mix(&self, other: &Self, t: f32) -> Self;

    /// As [`mix`](Self::mix), on a way that bends.
    fn mix_along(&self, other: &Self, _bend: Bend, t: f32) -> Self {
        self.mix(other, t)
    }
}

impl Mix for f32 {
    fn mix(&self, other: &Self, t: f32) -> Self {
        self + (other - self) * t
    }
}

impl Mix for Point {
    fn mix(&self, other: &Self, t: f32) -> Self {
        Self::from_xy(self.x.mix(&other.x, t), self.y.mix(&other.y, t))
    }

    fn mix_along(&self, other: &Self, bend: Bend, t: f32) -> Self {
        Curve {
            from: *self,
            out: *self + bend.out,
            into: *other + bend.into,
            to: *other,
        }
        .point_at(t)
    }
}

impl Mix for [f32; 3] {
    fn mix(&self, other: &Self, t: f32) -> Self {
        std::array::from_fn(|i| self[i].mix(&other[i], t))
    }
}

impl Mix for Vec<f32> {
    fn mix(&self, other: &Self, t: f32) -> Self {
        if self.len() != other.len() {
            return self.clone();
        }
        self.iter().zip(other).map(|(a, b)| a.mix(b, t)).collect()
    }
}

/// How the way from one position to the next bends: where it leaves the first and enters the
/// second, from each of them.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Bend {
    pub(crate) out: Point,
    pub(crate) into: Point,
}

/// A cubic Bézier curve.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Curve {
    pub(crate) from: Point,
    pub(crate) out: Point,
    pub(crate) into: Point,
    pub(crate) to: Point,
}

/// Into how many lines a curve is taken apart to measure it.
const PIECES: usize = 24;

impl Curve {
    /// The point at `t` of the curve's own parameter.
    pub(crate) fn point(self, t: f32) -> Point {
        let u = 1.0 - t;
        let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        Point::from_xy(
            a * self.from.x + b * self.out.x + c * self.into.x + d * self.to.x,
            a * self.from.y + b * self.out.y + c * self.into.y + d * self.to.y,
        )
    }

    /// Whether it is a straight line, with nothing before its start or after its end.
    pub(crate) fn is_line(self) -> bool {
        self.out == self.from && self.into == self.to
    }

    /// How far each of its pieces ends from its start.
    fn lengths(self) -> [f32; PIECES] {
        let mut lengths = [0.0; PIECES];
        let (mut last, mut sum) = (self.from, 0.0);
        for (i, length) in lengths.iter_mut().enumerate() {
            let next = self.point((i + 1) as f32 / PIECES as f32);
            sum += last.distance(next);
            (*length, last) = (sum, next);
        }
        lengths
    }

    /// How long it is.
    pub(crate) fn length(self) -> f32 {
        if self.is_line() {
            self.from.distance(self.to)
        } else {
            self.lengths()[PIECES - 1]
        }
    }

    /// The point at a part of its length, 0 to 1.
    pub(crate) fn point_at(self, part: f32) -> Point {
        if self.is_line() {
            return self.from.mix(&self.to, part.clamp(0.0, 1.0));
        }
        self.point(self.parameter(part))
    }

    /// The part of it between two parts of its length, 0 to 1.
    pub(crate) fn between(self, start: f32, end: f32) -> Self {
        if self.is_line() {
            let (from, to) = (self.point_at(start), self.point_at(end));
            return Self {
                from,
                out: from,
                into: to,
                to,
            };
        }
        let (start, end) = (self.parameter(start), self.parameter(end));
        let (_, rest) = self.split(start);
        let end = if start < 1.0 {
            (end - start) / (1.0 - start)
        } else {
            1.0
        };
        rest.split(end).0
    }

    /// Its own parameter at a part of its length.
    fn parameter(self, part: f32) -> f32 {
        let lengths = self.lengths();
        let wanted = part * lengths[PIECES - 1];
        if wanted <= 0.0 {
            return 0.0;
        }
        let Some(i) = lengths.iter().position(|&length| length >= wanted) else {
            return 1.0;
        };
        let before = if i == 0 { 0.0 } else { lengths[i - 1] };
        let step = lengths[i] - before;
        let within = if step > 0.0 {
            (wanted - before) / step
        } else {
            0.0
        };
        (i as f32 + within) / PIECES as f32
    }

    fn split(self, t: f32) -> (Self, Self) {
        let [a, b, c] = [
            self.from.mix(&self.out, t),
            self.out.mix(&self.into, t),
            self.into.mix(&self.to, t),
        ];
        let [d, e] = [a.mix(&b, t), b.mix(&c, t)];
        let middle = d.mix(&e, t);
        (
            Self {
                from: self.from,
                out: a,
                into: d,
                to: middle,
            },
            Self {
                from: middle,
                out: e,
                into: c,
                to: self.to,
            },
        )
    }
}

/// How the way between two keys speeds up and slows down: the curve from (0, 0) to (1, 1)
/// with these control points.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ease {
    first: [f32; 2],
    second: [f32; 2],
}

impl Ease {
    /// `first` and `second` are the control points; time doesn't run back.
    pub(crate) fn new(first: [f32; 2], second: [f32; 2]) -> Self {
        Self {
            first: [first[0].clamp(0.0, 1.0), first[1]],
            second: [second[0].clamp(0.0, 1.0), second[1]],
        }
    }

    /// How far the value is when `x` of the time has passed.
    pub(crate) fn at(self, x: f32) -> f32 {
        let ([x1, y1], [x2, y2]) = (self.first, self.second);
        if (x1 - y1).abs() < f32::EPSILON && (x2 - y2).abs() < f32::EPSILON {
            return x;
        }
        let bezier = |a: f32, b: f32, t: f32| {
            let u = 1.0 - t;
            3.0 * u * u * t * a + 3.0 * u * t * t * b + t * t * t
        };
        // Where the time is `x`: it only grows on the way
        let (mut low, mut high) = (0.0_f32, 1.0_f32);
        for _ in 0..20 {
            let middle = f32::midpoint(low, high);
            if bezier(x1, x2, middle) < x {
                low = middle;
            } else {
                high = middle;
            }
        }
        bezier(y1, y2, f32::midpoint(low, high))
    }
}

/// One way between two values.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Key<T> {
    /// The frames it starts and ends at.
    pub(crate) start: f32,
    pub(crate) end: f32,
    pub(crate) from: T,
    pub(crate) to: T,
    /// Without one the value stays what it is until the end.
    pub(crate) ease: Option<Ease>,
    pub(crate) bend: Option<Bend>,
}

/// A value for every frame.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Animated<T> {
    /// The same in all of them.
    Fixed(T),
    /// In the order of their frames, never empty.
    Keys(Vec<Key<T>>),
}

impl<T: Mix> Animated<T> {
    /// The value in a frame.
    pub(crate) fn at(&self, frame: f32) -> T {
        let keys = match self {
            Self::Fixed(value) => return value.clone(),
            Self::Keys(keys) => keys,
        };
        let i = keys.partition_point(|key| key.start <= frame);
        let Some(key) = i.checked_sub(1).and_then(|i| keys.get(i)) else {
            return keys[0].from.clone();
        };
        if frame >= key.end {
            return key.to.clone();
        }
        let Some(ease) = key.ease else {
            return key.from.clone();
        };
        let t = ease.at((frame - key.start) / (key.end - key.start));
        match key.bend {
            Some(bend) => key.from.mix_along(&key.to, bend, t),
            None => key.from.mix(&key.to, t),
        }
    }
}
