//! The wave a press makes in a button, as in Telegram Desktop (`Ui::RippleAnimation`), if the
//! theme wants that.

use std::time::Instant;

use gpui::{
    App, Bounds, Canvas, Corners, Hitbox, HitboxBehavior, MouseButton, MouseDownEvent,
    MouseUpEvent, PathBuilder, Pixels, Point, Rgba, Window, canvas, fill, point, prelude::*, px,
    size,
};

use self::waves::{Seen, Waves};
use crate::tokens::Motion;

mod outline;
mod waves;

/// The place for the waves in a button.
pub type Ripple = Canvas<Hitbox>;

/// What of a button a wave goes over.
#[derive(Debug, Clone, Copy)]
enum Over {
    /// All of it, with corners as round as this.
    All(Corners<Pixels>),
    /// A circle so wide in its middle.
    Middle(Pixels),
    /// A circle so wide whose top left corner is there.
    At(Point<Pixels>, Pixels),
}

impl Over {
    /// That place in a button that is there, and how round its corners are.
    fn place(self, button: Bounds<Pixels>) -> (Bounds<Pixels>, Corners<Pixels>) {
        let circle = |origin, wide| {
            let place = Bounds::new(origin, size(wide, wide));
            (place, Corners::all(wide / 2.0))
        };
        match self {
            Self::All(corners) => (button, corners.clamp_radii_for_quad_size(button.size)),
            Self::Middle(wide) => {
                let half = point(wide / 2.0, wide / 2.0);
                circle(button.center() - half, wide)
            }
            Self::At(at, wide) => circle(button.origin + at, wide),
        }
    }
}

/// What a button as round as this has in it before all else for a press of the pointer to make a
/// wave of this `color`. The button has an id, or is in something that has.
pub fn ripple(color: Rgba, radius: Pixels) -> Option<Ripple> {
    waves_in(color, Over::All(Corners::all(radius)))
}

/// The same for a button whose corners aren't all alike.
pub fn ripple_corners(color: Rgba, corners: Corners<Pixels>) -> Option<Ripple> {
    waves_in(color, Over::All(corners))
}

/// The same with a circle `wide` in the middle of the button, however large that is.
pub fn ripple_circle(color: Rgba, wide: Pixels) -> Option<Ripple> {
    waves_in(color, Over::Middle(wide))
}

/// The same with a circle `wide` whose top left corner is there in the button.
pub fn ripple_at(color: Rgba, at: Point<Pixels>, wide: Pixels) -> Option<Ripple> {
    waves_in(color, Over::At(at, wide))
}

fn waves_in(color: Rgba, over: Over) -> Option<Ripple> {
    let waves = || {
        let hitbox = |button, window: &mut Window, _: &mut App| {
            window.insert_hitbox(button, HitboxBehavior::Normal)
        };
        let draw = move |button, hitbox, window: &mut Window, cx: &mut App| {
            let (place, corners) = over.place(button);
            draw(place, corners, color, hitbox, window, cx);
        };
        canvas(hitbox, draw).absolute().inset_0()
    };
    Motion::get().rippling.then(waves)
}

fn draw(
    place: Bounds<Pixels>,
    corners: Corners<Pixels>,
    color: Rgba,
    button: Hitbox,
    window: &mut Window,
    cx: &mut App,
) {
    let waves = window.use_keyed_state("ripple", cx, |_, _| Waves::default());
    let seen = waves.read(cx).seen(Instant::now(), cx.reduce_motion());
    let seen = seen.collect::<Vec<_>>();
    for wave in &seen {
        draw_wave(wave, place, corners, color, window);
    }
    if seen.iter().any(Seen::is_moving) {
        window.request_animation_frame();
    }
    let pressed = waves.clone();
    window.on_mouse_event(move |event: &MouseDownEvent, phase, window, cx| {
        // What is in the button and can be pressed itself kept it until now
        if phase.bubble() && event.button == MouseButton::Left && button.is_hovered(window) {
            let from = event.position - place.origin;
            pressed.update(cx, |waves, cx| {
                waves.press([from.x.into(), from.y.into()], Instant::now());
                cx.notify();
            });
        }
    });
    window.on_mouse_event(move |event: &MouseUpEvent, phase, _, cx| {
        if phase.capture() && event.button == MouseButton::Left {
            waves.update(cx, |waves, cx| {
                if waves.release(Instant::now()) {
                    cx.notify();
                }
            });
        }
    });
}

fn draw_wave(
    wave: &Seen,
    place: Bounds<Pixels>,
    corners: Corners<Pixels>,
    color: Rgba,
    window: &mut Window,
) {
    let color = Rgba {
        a: color.a * wave.left,
        ..color
    };
    if wave.grown == 1.0 {
        window.paint_quad(fill(place, color).corner_radii(corners));
        return;
    }
    let wide = [place.size.width.into(), place.size.height.into()];
    let round = [
        corners.top_left,
        corners.top_right,
        corners.bottom_right,
        corners.bottom_left,
    ];
    let radius = wave.grown * farthest(wave.from, wide);
    let button = outline::rounded(wide, round.map(Into::into));
    let circle = outline::cut(outline::circle(wave.from, radius), &button);
    let points = circle.into_iter();
    let points = points.map(|[x, y]| place.origin + point(px(x), px(y)));
    let mut path = PathBuilder::fill();
    path.add_polygon(&points.collect::<Vec<_>>(), true);
    // Nothing is seen of one that only began
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

/// How far the farthest corner of something of this size is `from` there.
fn farthest(from: [f32; 2], size: [f32; 2]) -> f32 {
    let [x, y] = [0, 1].map(|at| from[at].abs().max((size[at] - from[at]).abs()));
    x.hypot(y)
}

#[cfg(test)]
mod tests;
