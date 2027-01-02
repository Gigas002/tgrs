//! The wave a press makes in a button, as in Telegram Desktop (`Ui::RippleAnimation`), if the
//! theme wants that.

use xilem::{
    Color,
    masonry::{
        core::Property,
        imaging::Painter,
        kurbo::{Circle, Insets, Point, Rect, Size},
    },
};

#[cfg(test)]
mod tests;

/// Seconds a wave takes to go over the button.
const GROWS: f64 = 0.65;
/// Seconds it is seen once the button isn't pressed any more.
const FADES: f64 = 0.2;

/// What of a button a wave goes over.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub enum Over {
    /// All of it.
    #[default]
    All,
    /// A circle so wide in its middle, however large the button is.
    Middle(f64),
    /// A circle so wide whose top left corner is there in it.
    At(Point, f64),
}

/// The wave a press makes, as a property of a button.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Ripple {
    /// Its color; there is none if that is clear.
    pub color: Color,
    /// What it goes over.
    pub over: Over,
    /// It doesn't move: all of it is there at once, and gone at once.
    pub still: bool,
}

impl Ripple {
    /// None.
    pub const NONE: Self = Self {
        color: Color::TRANSPARENT,
        over: Over::All,
        still: false,
    };

    /// This one over something else.
    #[must_use]
    pub const fn over(self, over: Over) -> Self {
        Self { over, ..self }
    }

    /// Where it is in a button that is there with its corners as round as this, and how round
    /// those of that place are.
    fn place(&self, button: Rect, corners: [f64; 4]) -> (Rect, [f64; 4]) {
        let circle = |place: Rect| (place, [place.width() / 2.0; 4]);
        match self.over {
            Over::All => (button, corners),
            Over::Middle(wide) => {
                let middle = Rect::from_center_size(button.center(), Size::new(wide, wide));
                circle(middle)
            }
            Over::At(at, wide) => {
                let corner = button.origin() + at.to_vec2();
                circle(Rect::from_origin_size(corner, Size::new(wide, wide)))
            }
        }
    }

    /// How far it goes over the edges of a button of this `size`.
    pub(crate) fn beyond(&self, size: Size) -> Insets {
        let button = size.to_rect();
        let (place, _) = self.place(button, [0.0; 4]);
        (place - button).nonnegative()
    }
}

impl Default for Ripple {
    fn default() -> Self {
        Self::NONE
    }
}

impl Property for Ripple {
    fn static_default() -> &'static Self {
        &Self::NONE
    }
}

#[derive(Debug, Clone, Copy)]
struct Wave {
    from: Point,
    /// Seconds since the press, and since that was over.
    since: f64,
    fading: Option<f64>,
}

impl Wave {
    /// How much of its way it went, from 0 to 1: fast at first (`anim::easeOutQuint`).
    fn grown(&self) -> f64 {
        1.0 - (1.0 - (self.since / GROWS).min(1.0)).powi(5)
    }

    /// How much of it is left, from 1 to 0.
    fn left(&self) -> f64 {
        1.0 - self.fading.map_or(0.0, |since| (since / FADES).min(1.0))
    }
}

/// The waves in a button: that of the last press, and those before it that are still seen.
#[derive(Debug, Default)]
pub(crate) struct Waves(Vec<Wave>);

impl Waves {
    /// The button is pressed there.
    pub(crate) fn press(&mut self, from: Point) {
        self.release();
        self.0.push(Wave {
            from,
            since: 0.0,
            fading: None,
        });
    }

    /// It isn't any more.
    pub(crate) fn release(&mut self) {
        for wave in &mut self.0 {
            wave.fading.get_or_insert(0.0);
        }
    }

    /// So many seconds passed; whether they are others after some more.
    pub(crate) fn pass(&mut self, seconds: f64) -> bool {
        for wave in &mut self.0 {
            wave.since += seconds;
            wave.fading = wave.fading.map(|since| since + seconds);
        }
        self.0.retain(|wave| wave.left() > 0.0);
        let moves = |wave: &Wave| wave.fading.is_some() || wave.grown() < 1.0;
        self.0.iter().any(moves)
    }

    /// Draws them as `ripple` says in the button that is there, with its corners as round as
    /// this: from that at the top left, clockwise.
    pub(crate) fn draw(
        &self,
        ripple: &Ripple,
        button: Rect,
        corners: [f64; 4],
        painter: &mut Painter<'_>,
    ) {
        if self.0.is_empty() {
            return;
        }
        let (place, [top_left, top_right, bottom_right, bottom_left]) =
            ripple.place(button, corners);
        let shape = place.to_rounded_rect((top_left, top_right, bottom_right, bottom_left));
        for wave in &self.0 {
            let (grown, left) = match (ripple.still, wave.fading) {
                (false, _) => (wave.grown(), wave.left()),
                (true, None) => (1.0, 1.0),
                (true, Some(_)) => continue,
            };
            let color = ripple.color.multiply_alpha(left as f32);
            if grown == 1.0 {
                painter.fill(shape, color).draw();
            } else {
                let radius = grown * farthest(wave.from, place);
                painter.push_fill_clip(shape);
                painter.fill(Circle::new(wave.from, radius), color).draw();
                painter.pop_clip();
            }
        }
    }
}

/// How far the farthest corner of `place` is `from` there.
fn farthest(from: Point, place: Rect) -> f64 {
    let x = (from.x - place.x0).abs().max((from.x - place.x1).abs());
    let y = (from.y - place.y0).abs().max((from.y - place.y1).abs());
    x.hypot(y)
}
