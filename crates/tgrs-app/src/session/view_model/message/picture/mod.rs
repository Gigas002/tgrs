//! Pictures from one edge of their bubble to the other (`[chat] media = "edges"`).

#[cfg(test)]
mod tests;

/// The least width and height of a picture.
const LEAST: f32 = 100.0;
/// The least width of one with something else in the bubble.
const LEAST_WITH_OTHERS: f32 = 200.0;
/// How much of its height is seen at least where some of it is cut off.
const SEEN: f32 = 0.75;

/// What a picture has to fit, in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Room {
    /// The widest its bubble gets.
    pub bubble: f32,
    /// The widest and highest a picture gets: the theme's `[chat] media_max_width`.
    pub widest: f32,
    /// How wide what is written on it is.
    pub time: f32,
    /// How wide the bubble is for what else is in it; `None` if there is nothing else.
    pub others: Option<f32>,
}

/// Where a picture is drawn.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// Its width and height, in logical pixels.
    pub size: (f32, f32),
    /// It covers all of that, and what is too high of it is cut off. Otherwise all of it is
    /// seen, with something behind it.
    pub covers: bool,
}

/// How large a picture of `pixels` is without a bubble: as it is, but at most `most` wide and
/// high.
pub fn floating((width, height): (i32, i32), most: f32) -> (f32, f32) {
    if width <= 0 || height <= 0 {
        return (most, most);
    }
    let (width, height) = (width as f32, height as f32);
    let scale = (most / width).min(most / height).min(1.0);
    ((width * scale).round(), (height * scale).round())
}

/// Where a picture of `pixels` is drawn: as large as it is if there is room for that, and as
/// wide as its bubble.
pub fn place((width, height): (i32, i32), room: Room) -> Place {
    let most = room.bubble.min(room.widest).max(1.0);
    let (width, height) = if width > 0 && height > 0 {
        (width as f32, height as f32)
    } else {
        // It isn't known what size it has
        (most, most * 0.75)
    };
    let scale = (most / width).min(most / height).min(1.0);
    let least = if room.others.is_some() {
        LEAST_WITH_OTHERS
    } else {
        LEAST
    };
    let wide = (width * scale).max(least).max(room.time);
    let wide = wide.max(room.others.unwrap_or(0.0)).min(most).round();
    let high = (height * scale).max(LEAST).round();
    // How high all of it is in this width
    let whole = (wide * height / width).round();
    let covers = whole >= high && whole * SEEN <= high;
    // Without a bubble a little of it may be cut off
    let grows = covers && room.others.is_some();
    Place {
        size: (wide, if grows { whole } else { high }),
        covers,
    }
}
