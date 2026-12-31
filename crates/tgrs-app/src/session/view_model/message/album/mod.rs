//! Where the pictures of an album are.

use crate::theme::chat::Albums;

mod mosaic;

#[cfg(test)]
mod tests;

/// The space between two pictures with space around all of them, in logical pixels.
pub const GAP: f32 = 3.0;

/// What the pictures of an album have to fit, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// The widest they get together: the theme's `[chat] media_max_width`.
    pub widest: f32,
    /// How wide their bubble gets.
    pub bubble: f32,
    /// The space between two of them.
    pub gap: f32,
}

/// Where one of them is, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tile {
    /// From the left of all of them.
    pub left: f32,
    /// From the top of all of them.
    pub top: f32,
    /// Its width.
    pub width: f32,
    /// Its height.
    pub height: f32,
    /// Its corners that are corners of all of them: top left, top right, bottom right and
    /// bottom left.
    pub outer: [bool; 4],
}

impl Tile {
    /// Its corners, where `around` are those of all of them; the others are `inner`.
    pub fn corners<R: Copy>(&self, around: [R; 4], inner: R) -> [R; 4] {
        std::array::from_fn(|at| if self.outer[at] { around[at] } else { inner })
    }
}

/// Where all of them are.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Tiles {
    /// How large they are together.
    pub size: (f32, f32),
    /// Each of them, in their order.
    pub tiles: Vec<Tile>,
}

impl Tiles {
    /// Those at these left, top, right and bottom edges.
    fn new(edges: impl IntoIterator<Item = [f32; 4]>) -> Self {
        let edges: Vec<_> = edges.into_iter().collect();
        let most = |of: usize| edges.iter().map(|tile| tile[of]).fold(0.0, f32::max);
        let size = (most(2), most(3));
        let tiles = edges.iter().map(|&[left, top, right, bottom]| {
            let (first, highest) = (left < 0.5, top < 0.5);
            let (last, lowest) = (right > size.0 - 0.5, bottom > size.1 - 0.5);
            Tile {
                left,
                top,
                width: right - left,
                height: bottom - top,
                outer: [
                    highest && first,
                    highest && last,
                    lowest && last,
                    lowest && first,
                ],
            }
        });
        Self {
            size,
            tiles: tiles.collect(),
        }
    }
}

/// Where pictures of these sizes `in_pixels` are; the size of one is 0 if it isn't known.
pub fn tiles(in_pixels: &[(i32, i32)], look: Albums, room: Room) -> Tiles {
    let mosaic = match look {
        Albums::Rows => None,
        Albums::Mosaic => mosaic::tiles(in_pixels, room),
    };
    mosaic.unwrap_or_else(|| rows(in_pixels, room))
}

/// In rows with a fixed number of them in each.
fn rows(in_pixels: &[(i32, i32)], room: Room) -> Tiles {
    let widest = room.widest.max(120.0);
    let ratios: Vec<f32> = in_pixels
        .iter()
        .map(|&(width, height)| {
            if width > 0 && height > 0 {
                (width as f32 / height as f32).clamp(0.55, 2.2)
            } else {
                1.25
            }
        })
        .collect();
    let counts: &[usize] = match *ratios {
        [] => &[],
        [_] => &[1],
        [first, second] if first > 1.75 && second > 1.75 => &[1, 1],
        [_, _] => &[2],
        [first, _, _] if first >= 1.15 => &[1, 2],
        [_, _, _] => &[3],
        [_, _, _, _] => &[2, 2],
        _ => match ratios.len() {
            5 => &[2, 3],
            6 => &[3, 3],
            7 => &[2, 2, 3],
            8 => &[2, 3, 3],
            9 => &[3, 3, 3],
            _ => &[2, 3, 2],
        },
    };
    let gaps = |count: usize| room.gap * count.saturating_sub(1) as f32;
    let mut left = ratios.as_slice();
    let mut counts = counts.iter();
    let mut top = 0.0;
    let mut edges = Vec::with_capacity(ratios.len());
    while !left.is_empty() {
        // Those that are left after the last of them are in one more
        let count = counts.next().map_or(left.len(), |count| *count);
        let (row, others) = left.split_at(count.min(left.len()));
        left = others;
        let within = (widest - gaps(row.len())).max(48.0 * row.len() as f32);
        let all: f32 = row.iter().sum();
        let high = (within / all.max(0.5)).clamp(72.0, (widest * 0.72).max(96.0));
        let widths = row.iter().map(|ratio| (ratio * high).max(48.0));
        let all: f32 = widths.clone().sum();
        // As wide as there is room for, and lower in a narrow window
        let wide = (room.bubble.min(widest) - gaps(row.len())).max(1.0);
        let high = high * wide / within;
        let mut from = 0.0;
        for width in widths {
            let to = from + width * wide / all;
            edges.push([from, top, to, top + high]);
            from = to + room.gap;
        }
        top += high + room.gap;
    }
    Tiles::new(edges)
}
