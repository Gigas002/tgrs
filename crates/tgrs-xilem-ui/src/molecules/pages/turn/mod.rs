//! Where pages are while one takes the place of another, as the steps of Telegram Desktop's
//! `intro` do.

#[cfg(test)]
mod tests;

/// Width of what slides.
const WIDTH: f64 = 380.0;
/// How far under its place a page comes from when the cover over it goes.
const UNDER: f64 = 320.0;
/// How far under its place the page with the cover comes from.
const COVERED: f64 = 200.0;

/// How a page takes the place of the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Turn {
    /// It comes from the right, and the other goes to the left.
    Ahead,
    /// The other way around.
    Back,
    /// The other had a cover: that goes up, and the page comes from under its place.
    Uncover,
    /// It has a cover, which comes down, and the other goes down.
    Cover,
}

/// Where a page is while it turns.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// How far to the right of its place.
    pub x: f64,
    /// How far under it.
    pub y: f64,
    /// How much of it is seen, from 0 to 1.
    pub seen: f64,
}

impl Place {
    /// Where a page is that doesn't turn.
    pub const OWN: Self = Self {
        x: 0.0,
        y: 0.0,
        seen: 1.0,
    };
}

impl Turn {
    /// Where the page that comes is once `part` of the time has passed.
    pub fn page(self, part: f64) -> Place {
        let (x, y) = match self {
            Self::Ahead => (WIDTH, 0.0),
            Self::Back => (-WIDTH, 0.0),
            Self::Uncover => (0.0, UNDER),
            Self::Cover => (0.0, COVERED),
        };
        let (way, seen) = match self {
            Self::Ahead | Self::Back => (out(part), into(part)),
            Self::Uncover => (part, part),
            Self::Cover => (out(part), out(part)),
        };
        Place {
            x: x * (1.0 - way),
            y: y * (1.0 - way),
            seen,
        }
    }

    /// Where the one before it is then.
    pub fn before(self, part: f64) -> Place {
        let (x, y) = match self {
            Self::Ahead => (-WIDTH, 0.0),
            Self::Back => (WIDTH, 0.0),
            Self::Uncover => (0.0, COVERED),
            Self::Cover => (0.0, UNDER),
        };
        let (way, gone) = match self {
            Self::Ahead | Self::Back => (into(part), out(part)),
            Self::Uncover => (part, part),
            Self::Cover => (out(part), out(part)),
        };
        Place {
            x: x * way,
            y: y * way,
            seen: 1.0 - gone,
        }
    }

    /// How much of the cover is over the window's edge then, from 0 to 1.
    pub fn uncovered(self, part: f64) -> f64 {
        match self {
            Self::Uncover => part,
            Self::Cover => 1.0 - out(part),
            Self::Ahead | Self::Back => 0.0,
        }
    }
}

/// `easeOutCirc`.
fn out(part: f64) -> f64 {
    (1.0 - (part - 1.0).powi(2)).max(0.0).sqrt()
}

/// `easeInCirc`.
fn into(part: f64) -> f64 {
    1.0 - (1.0 - part.powi(2)).max(0.0).sqrt()
}
