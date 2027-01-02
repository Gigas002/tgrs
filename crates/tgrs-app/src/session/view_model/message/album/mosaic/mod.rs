//! The pictures of an album by the rules of Telegram Desktop (`Ui::LayoutMediaGroup`): beside
//! or under each other, so that as little as possible is cut off of them.

#[cfg(test)]
mod tests;

use super::{Room, Tiles};

/// The least width of one of them, in logical pixels.
const LEAST: f64 = 100.0;

/// The shape of a picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Shape {
    Wide,
    Square,
    Narrow,
}

impl Shape {
    fn of(ratio: f64) -> Self {
        if ratio > 1.2 {
            Self::Wide
        } else if ratio < 0.8 {
            Self::Narrow
        } else {
            Self::Square
        }
    }
}

/// Where one is: from the left, from the top, and its width and height.
type Spot = [f64; 4];

/// Where they are; `None` if there are more than the rules are made for.
pub(super) fn tiles(in_pixels: &[(i32, i32)], room: Room) -> Option<Tiles> {
    let sides = in_pixels
        .iter()
        .map(|&(width, height)| (f64::from(width.max(1)), f64::from(height.max(1))));
    let ratios: Vec<f64> = sides.map(|(width, height)| width / height).collect();
    let group = Group {
        side: f64::from(room.widest.max(120.0)),
        gap: f64::from(room.gap),
        // The sum begins at 1 in Telegram Desktop
        average: (1.0 + ratios.iter().sum::<f64>()) / ratios.len().max(1) as f64,
    };
    let spots = group.spots(&ratios)?;
    let wide = spots.iter().map(|spot| spot[0] + spot[2]);
    let wide = wide.fold(1.0, f64::max);
    let high = spots.iter().map(|spot| spot[1] + spot[3]);
    let high = high.fold(1.0, f64::max);
    let scale = (f64::from(room.bubble) / wide).min(1.0);
    let edges = spots.into_iter().map(|[left, top, width, height]| {
        // The gap beside one is a part of it for this, so that all gaps are the same
        let end = |end: f64, last: f64| {
            let gap = if end + 0.5 < last { group.gap } else { 0.0 };
            ((end + gap) * scale).round() - (gap * scale).round()
        };
        let (left_edge, top_edge) = ((left * scale).round(), (top * scale).round());
        let right = end(left + width, wide).max(left_edge + 1.0);
        let bottom = end(top + height, high).max(top_edge + 1.0);
        [left_edge, top_edge, right, bottom].map(|edge| edge as f32)
    });
    Some(Tiles::new(edges))
}

/// What the pictures are arranged in.
struct Group {
    /// How wide and high they are together at most.
    side: f64,
    gap: f64,
    /// Of the ratios of their widths to their heights.
    average: f64,
}

impl Group {
    fn spots(&self, ratios: &[f64]) -> Option<Vec<Spot>> {
        let few = match *ratios {
            [ratio] => {
                let height = (self.side / ratio + 1e-9).floor().max(1.0);
                return Some(vec![[0.0, 0.0, self.side, height]]);
            }
            _ if ratios.iter().any(|ratio| *ratio > 2.0) => None,
            [first, second] => Some(self.two(first, second)),
            [first, second, third] => Some(self.three([first, second, third])),
            [first, second, third, fourth] => Some(self.four([first, second, third, fourth])),
            _ => None,
        };
        let few = few.filter(|spots| spots.iter().all(|spot| spot[2] >= 1.0 && spot[3] >= 1.0));
        few.or_else(|| self.lines(ratios))
    }

    fn two(&self, first: f64, second: f64) -> Vec<Spot> {
        let Self { side, gap, .. } = *self;
        let shapes = [Shape::of(first), Shape::of(second)];
        if shapes == [Shape::Wide; 2] && self.average > 1.4 && second - first < 0.2 {
            let height = (side / first).min(side / second).min((side - gap) / 2.0);
            let height = height.round();
            return vec![[0.0, 0.0, side, height], [0.0, height + gap, side, height]];
        }
        let widths = if shapes == [Shape::Wide; 2] || shapes == [Shape::Square; 2] {
            [((side - gap) / 2.0).floor(); 2]
        } else {
            let both = side - gap;
            let as_high = both / first / (1.0 / first + 1.0 / second);
            let width = (0.4 * both).max(as_high).round();
            let width = width.min(both - (LEAST * 1.5).round());
            [both - width, width]
        };
        let height = (widths[0] / first)
            .min(widths[1] / second)
            .min(side)
            .round();
        vec![
            [0.0, 0.0, widths[0], height],
            [widths[0] + gap, 0.0, widths[1], height],
        ]
    }

    fn three(&self, [first, second, third]: [f64; 3]) -> Vec<Spot> {
        let Self { side, gap, .. } = *self;
        let both = side - gap;
        if Shape::of(first) == Shape::Narrow {
            // The first at the left, the others under each other
            let low = (both / 2.0).min(second * both / (third + second)).round();
            let high = side - low - gap;
            let right = (both / 2.0).min((low * third).min(high * second));
            let right = right.round().max(LEAST);
            let left = (side * first).round().min(both - right);
            return vec![
                [0.0, 0.0, left, side],
                [left + gap, 0.0, right, high],
                [left + gap, high + gap, right, low],
            ];
        }
        // The first at the top, the others beside each other
        let high = (side / first).min(both * 0.66).round();
        let left = (both / 2.0).floor();
        let low = (left / second).min(left / third).round();
        let low = low.min(side - high - gap);
        vec![
            [0.0, 0.0, side, high],
            [0.0, high + gap, left, low],
            [left + gap, high + gap, both - left, low],
        ]
    }

    fn four(&self, [first, second, third, fourth]: [f64; 4]) -> Vec<Spot> {
        let Self { side, gap, .. } = *self;
        let three = side - 2.0 * gap;
        if Shape::of(first) == Shape::Wide {
            // The first at the top, the others beside each other
            let high = (side / first).min((side - gap) * 0.66).round();
            let low = (three / (second + third + fourth)).round();
            let left = (three * 0.4).min(low * second).round().max(LEAST);
            let right = (three * 0.33).max(LEAST).max(low * fourth).round();
            let middle = three - left - right;
            let low = low.min(side - high - gap);
            let top = high + gap;
            return vec![
                [0.0, 0.0, side, high],
                [0.0, top, left, low],
                [left + gap, top, middle, low],
                [left + middle + 2.0 * gap, top, right, low],
            ];
        }
        // The first at the left, the others under each other
        let left = (side * first).min((side - gap) * 0.6).round();
        let width = (three / (1.0 / second + 1.0 / third + 1.0 / fourth)).round();
        let high = (width / second).round();
        let middle = (width / third).round();
        let low = three - high - middle;
        let right = width.min(side - left - gap).max(LEAST);
        vec![
            [0.0, 0.0, left, side],
            [left + gap, 0.0, right, high],
            [left + gap, high + gap, right, middle],
            [left + gap, high + middle + 2.0 * gap, right, low],
        ]
    }

    /// In two to four lines, each as wide as all: those that make them nearest to 4/3 as high
    /// as they are wide.
    fn lines(&self, ratios: &[f64]) -> Option<Vec<Spot>> {
        let Self { side, gap, .. } = *self;
        let cropped = |ratio: &f64| {
            if self.average > 1.1 {
                ratio.clamp(1.0, 2.75)
            } else {
                ratio.clamp(0.6667, 1.0)
            }
        };
        let ratios: Vec<f64> = ratios.iter().map(cropped).collect();
        let highest = (side * 4.0 / 3.0).floor();
        let mut best: Option<(f64, Vec<usize>, Vec<f64>)> = None;
        for counts in self.ways(ratios.len()) {
            let mut left = ratios.as_slice();
            let heights: Vec<f64> = counts
                .iter()
                .map(|&count| {
                    let (line, others) = left.split_at(count);
                    left = others;
                    (side - (count - 1) as f64 * gap) / line.iter().sum::<f64>()
                })
                .collect();
            let all = heights.iter().sum::<f64>() + gap * (counts.len() - 1) as f64;
            let mut off = (all - highest).abs();
            if heights.iter().any(|height| *height < LEAST) {
                off *= 1.5;
            }
            if counts.windows(2).any(|lines| lines[0] > lines[1]) {
                off *= 1.5;
            }
            if best.as_ref().is_none_or(|(least, ..)| off < *least) {
                best = Some((off, counts, heights));
            }
        }
        let (_, counts, heights) = best?;
        let mut spots = Vec::with_capacity(ratios.len());
        let mut left = ratios.as_slice();
        let mut top = 0.0;
        for (count, height) in counts.into_iter().zip(heights) {
            let (line, others) = left.split_at(count);
            left = others;
            let mut from = 0.0;
            for (at, ratio) in line.iter().enumerate() {
                let width = if at + 1 == count {
                    side - from
                } else {
                    (ratio * height).round()
                };
                spots.push([from, top, width, height.round()]);
                from += width + gap;
            }
            top += height.round() + gap;
        }
        Some(spots)
    }

    /// How many of `count` can be in each line: at most three, or four in the middle one of
    /// three when they are narrow.
    fn ways(&self, count: usize) -> Vec<Vec<usize>> {
        let middle = if self.average < 0.85 { 4 } else { 3 };
        let most: [&[usize]; 3] = [&[3, 3], &[3, middle, 3], &[3, 3, 3, 3]];
        most.into_iter()
            .flat_map(|most| splits(count, most))
            .collect()
    }
}

/// All ways to split `count` into as many numbers as `most` has, each at least 1 and at most
/// that; those with a smaller first one come first.
fn splits(count: usize, most: &[usize]) -> Vec<Vec<usize>> {
    let Some((first, others)) = most.split_first() else {
        return if count == 0 {
            vec![Vec::new()]
        } else {
            Vec::new()
        };
    };
    (1..=count.min(*first))
        .flat_map(|here| {
            let after = splits(count - here, others);
            after.into_iter().map(move |mut after| {
                after.insert(0, here);
                after
            })
        })
        .collect()
}
