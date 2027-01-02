//! The wave a press makes in a button, as in Telegram Desktop (`Ui::RippleAnimation`), if the
//! theme wants that.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use rune::{
    AnyPressHandler, Color, Curve, Easing, El, Live, PointerButton, Transition, Tween, Tx, el,
};

use crate::tokens::Motion;

/// How it grows over the button, `easeOutQuint`.
const GROWS: Curve = Curve::tween(0.65, Easing::cubic(0.22, 1.0, 0.36, 1.0));
/// How long it is seen once the button isn't pressed any more.
const FADES: Duration = Duration::from_millis(200);

/// What a press left in a button.
struct Wave {
    /// Tells it from the others.
    number: u64,
    /// The path of the place for it in the button.
    button: String,
    /// Where it began there.
    from: [f32; 2],
    /// How far it goes.
    radius: f32,
    /// How much of that it went, from 0 to 1.
    grown: Live<f32>,
    /// The button isn't pressed any more since that second.
    fading: Option<(Tween<f32>, f64)>,
}

thread_local! {
    /// The last one, and those before it that are still seen. Rune builds what it draws on one
    /// thread, and what it builds doesn't know what there was before.
    static WAVES: RefCell<Vec<Wave>> = const { RefCell::new(Vec::new()) };
    static NUMBER: Cell<u64> = const { Cell::new(0) };
}

/// The place for waves in a button, as of one time it was built.
#[derive(Default)]
struct Place {
    path: RefCell<String>,
    /// Where the mouse button went down, if that is the one to press with.
    pressed: Cell<Option<[f32; 2]>>,
    size: Cell<[f32; 2]>,
}

impl Place {
    fn begin(&self, tx: &mut Tx) {
        // The keyboard makes none
        let Some(from) = self.pressed.take() else {
            return;
        };
        let now = tx.clock();
        let number = NUMBER.replace(NUMBER.get() + 1);
        let grown = Live::new(0.0);
        WAVES.with_borrow_mut(|waves| {
            fade(waves, now);
            waves.push(Wave {
                number,
                button: self.path.borrow().clone(),
                from,
                radius: farthest(from, self.size.get()),
                grown: grown.clone(),
                fading: None,
            });
        });
        // It has to be there with nothing of it seen before it can grow: the first read is still
        // before that
        let button = self.path.borrow().clone();
        tx.read_presented_erased(button.clone(), move |_, _, tx| {
            tx.read_presented_erased(button, move |_, _, tx| {
                grown.set(1.0);
                tx.live_only();
            });
        });
    }
}

impl Wave {
    fn is_seen(&self, now: f64) -> bool {
        let since = self.fading.as_ref().map(|(_, since)| *since);
        since.is_none_or(|since| now - since < FADES.as_secs_f64())
    }

    fn fade(&mut self, now: f64) {
        let fading = || (Tween::linear(1.0, 0.0, FADES), now);
        self.fading.get_or_insert_with(fading);
    }

    fn shown(&self, color: Color) -> El {
        let [x, y] = self.from.map(|at| at - self.radius);
        let wide = 2.0 * self.radius;
        let circle = el()
            .key(format!("wave {}", self.number))
            .size(wide, wide)
            .radius(self.radius)
            .fill(color)
            .absolute(x, y)
            .transition(Transition::none())
            .live_scale(self.grown.smooth_with(GROWS));
        match &self.fading {
            Some((tween, _)) => circle.live_opacity(tween),
            None => circle,
        }
    }
}

/// The button of these isn't pressed any more.
fn fade(waves: &mut Vec<Wave>, now: f64) {
    waves.retain(|wave| wave.is_seen(now) && !Motion::is_still());
    waves.iter_mut().for_each(|wave| wave.fade(now));
}

/// How far the farthest corner of something of this size is `from` there.
fn farthest(from: [f32; 2], size: [f32; 2]) -> f32 {
    let [x, y] = [0, 1].map(|at| from[at].abs().max((size[at] - from[at]).abs()));
    x.hypot(y)
}

/// `button`, which has nothing in it yet and is as round as this, with a wave of this `color`
/// where it is pressed with the pointer.
pub fn ripple(button: El, color: Color, radius: f32) -> El {
    ripple_in(button, color, |place| {
        let place = place.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
        place.clip_rounded(radius)
    })
}

/// The same with a button whose corners aren't all alike: from that at the top left, clockwise.
pub fn ripple_corners(button: El, color: Color, corners: [f32; 4]) -> El {
    ripple_in(button, color, |place| {
        let place = place.pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
        place.clip_corners(corners)
    })
}

/// The same with a circle `wide` in the middle of the button, however large that is.
pub fn ripple_circle(button: El, color: Color, wide: f32) -> El {
    ripple_in(button, color, |place| {
        let circle = place
            .size(wide, wide)
            .shrink_by(0.0)
            .clip_rounded(wide / 2.0);
        let middle = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
        middle.center().child(circle)
    })
}

/// The same with a circle `wide` whose top left corner is there in the button.
pub fn ripple_at(button: El, color: Color, [x, y]: [f32; 2], wide: f32) -> El {
    ripple_in(button, color, |place| {
        let circle = place.size(wide, wide).clip_rounded(wide / 2.0);
        circle.absolute(x, y)
    })
}

fn ripple_in(button: El, color: Color, shaped: impl FnOnce(El) -> El) -> El {
    if !Motion::get().rippling {
        return button;
    }
    let place = Rc::new(Place::default());
    let (pressed, drawn, held) = (Rc::clone(&place), Rc::clone(&place), place);
    let waves = el()
        .key("waves")
        .on_any_press_handler(AnyPressHandler::any(move |mouse, at, tx| {
            // Whether this is the button that is pressed is said afterwards
            pressed
                .pressed
                .set((mouse == PointerButton::Primary).then_some([at.x, at.y]));
            pressed.size.set([at.w, at.h]);
            tx.live_only();
        }))
        .bind_path(move |path, place| {
            path.clone_into(&mut drawn.path.borrow_mut());
            WAVES.with_borrow(|waves| {
                let here = waves.iter().filter(|wave| wave.button == path);
                place.children.extend(here.map(|wave| wave.shown(color)));
            });
        });
    button
        .on_pressing_change_any(move |down, tx| {
            if down {
                held.begin(tx);
            } else {
                let now = tx.clock();
                WAVES.with_borrow_mut(|waves| fade(waves, now));
            }
        })
        .child(shaped(waves))
}

#[cfg(test)]
mod tests;
