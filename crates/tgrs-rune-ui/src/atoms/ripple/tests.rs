use rune::{Env, Runtime};

use super::*;
use crate::tokens::Motion;

/// Seconds between two pictures.
const FRAME: f64 = 1.0 / 60.0;
const SIZE: [f32; 2] = [100.0, 40.0];

struct Pressed {
    times: u32,
    /// Nothing moves.
    still: bool,
}

/// A window with a button that is as large as it, if presses make waves or don't.
fn window(rippling: bool) -> Runtime<Pressed> {
    moving(rippling, true)
}

/// The same where things move or don't.
fn moving(rippling: bool, moves: bool) -> Runtime<Pressed> {
    Motion {
        rippling,
        ..Motion::default()
    }
    .install();
    let button = |state: &Pressed, cx: &mut rune::Cx<Pressed>| {
        cx.reduced_motion(state.still);
        Motion::keep_still(state.still);
        // What is built anew has to go on
        let button = el().key("button").size(SIZE[0], SIZE[1]);
        let button = button.fill(Color::srgba(state.times));
        let button = ripple(button, Color::WHITE, 4.0);
        button.on_press(|state: &mut Pressed| state.times += 1)
    };
    let state = Pressed {
        times: 0,
        still: !moves,
    };
    let mut window = Runtime::new(state, button, SIZE.into(), Env::new(true, 1.0));
    window.frame(FRAME);
    window
}

/// How wide the waves are that are seen, from the first.
fn waves(window: &Runtime<Pressed>) -> Vec<f32> {
    let elements = window.elements().into_iter();
    let waves = elements.filter(|it| it.key.as_deref().is_some_and(|key| key.contains("wave ")));
    let waves = waves.filter(|wave| wave.opacity * wave.layer_opacity > 0.0);
    waves.map(|wave| wave.rect[2].round()).collect()
}

fn pass(window: &mut Runtime<Pressed>, seconds: f64) {
    for _ in 0..(seconds / FRAME).round() as u32 {
        window.frame(FRAME);
    }
}

#[test]
fn a_wave_goes_as_far_as_the_farthest_corner() {
    assert_eq!(farthest([0.0, 0.0], [30.0, 40.0]), 50.0);
    assert_eq!(farthest([15.0, 20.0], [30.0, 40.0]), 25.0);
    assert_eq!(farthest([-10.0, 20.0], [20.0, 20.0]), 1300.0_f32.sqrt());
}

#[test]
fn a_press_makes_a_wave_that_grows_from_there() {
    let mut window = window(true);
    assert_eq!(waves(&window), []);
    window.pointer_move(10.0, 20.0);
    window.pointer_down(10.0, 20.0);
    pass(&mut window, 0.05);
    let [early] = waves(&window)[..] else {
        panic!("one wave")
    };
    pass(&mut window, 0.1);
    let [later] = waves(&window)[..] else {
        panic!("one wave")
    };
    assert!(0.0 < early && early < later, "{early} {later}");
    pass(&mut window, 1.0);
    let whole = 2.0 * 90.0_f32.hypot(20.0);
    assert_eq!(waves(&window), [whole.round()], "as far as it has to go");
    window.pointer_up(10.0, 20.0);
    window.frame(FRAME);
    assert_eq!(window.state.times, 1, "the button still does what it does");
}

#[test]
fn it_fades_once_the_button_is_let_go() {
    let mut window = window(true);
    window.pointer_move(10.0, 20.0);
    window.pointer_down(10.0, 20.0);
    // So short a press is seen too
    window.pointer_up(10.0, 20.0);
    pass(&mut window, 0.1);
    assert_eq!(waves(&window).len(), 1);
    pass(&mut window, 0.3);
    assert_eq!(waves(&window), []);
}

#[test]
fn a_new_press_lets_the_last_wave_fade() {
    let mut window = window(true);
    window.pointer_move(10.0, 20.0);
    window.pointer_down(10.0, 20.0);
    pass(&mut window, 1.0);
    window.pointer_up(10.0, 20.0);
    window.frame(FRAME);
    window.pointer_down(10.0, 20.0);
    pass(&mut window, 0.1);
    assert_eq!(waves(&window).len(), 2);
    pass(&mut window, 0.3);
    assert_eq!(waves(&window).len(), 1);
}

#[test]
fn nothing_is_there_unless_the_theme_wants_it() {
    let mut window = window(false);
    window.pointer_move(10.0, 20.0);
    window.pointer_down(10.0, 20.0);
    pass(&mut window, 0.1);
    assert_eq!(waves(&window), []);
    window.pointer_up(10.0, 20.0);
    window.frame(FRAME);
    assert_eq!(window.state.times, 1);
}

#[test]
fn with_less_motion_it_is_there_at_once_and_gone_at_once() {
    let mut window = moving(true, false);
    window.pointer_move(10.0, 20.0);
    window.pointer_down(10.0, 20.0);
    pass(&mut window, 0.05);
    let whole = 2.0 * 90.0_f32.hypot(20.0);
    assert_eq!(waves(&window), [whole.round()]);
    window.pointer_up(10.0, 20.0);
    pass(&mut window, 0.05);
    assert_eq!(waves(&window), []);
}
