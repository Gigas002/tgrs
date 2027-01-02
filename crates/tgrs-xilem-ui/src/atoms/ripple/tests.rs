use super::*;

const BUTTON: Rect = Rect::new(10.0, 20.0, 70.0, 50.0);

/// How far each wave went and how much of it is left.
fn seen(waves: &Waves) -> Vec<(f64, f64)> {
    let seen = waves.0.iter();
    seen.map(|wave| (wave.grown(), wave.left())).collect()
}

#[test]
fn a_wave_goes_as_far_as_the_farthest_corner() {
    assert_eq!(farthest(Point::new(10.0, 20.0), BUTTON), 60_f64.hypot(30.0));
    assert_eq!(farthest(BUTTON.center(), BUTTON), 30_f64.hypot(15.0));
    assert_eq!(farthest(Point::new(0.0, 50.0), BUTTON), 70_f64.hypot(30.0));
}

#[test]
fn it_stays_in_the_button_or_in_a_circle_there() {
    let (size, corners) = (BUTTON.size(), [1.0, 2.0, 3.0, 4.0]);
    let all = Ripple::NONE;
    assert_eq!(all.place(BUTTON, corners), (BUTTON, corners));
    assert_eq!(all.beyond(size), Insets::ZERO);
    let middle = Ripple::NONE.over(Over::Middle(40.0));
    let place = Rect::new(20.0, 15.0, 60.0, 55.0);
    assert_eq!(middle.place(BUTTON, corners), (place, [20.0; 4]));
    assert_eq!(middle.beyond(size), Insets::new(0.0, 5.0, 0.0, 5.0));
    let at = Ripple::NONE.over(Over::At(Point::new(-8.0, -8.0), 38.0));
    let place = Rect::new(2.0, 12.0, 40.0, 50.0);
    assert_eq!(at.place(BUTTON, corners), (place, [19.0; 4]));
    assert_eq!(at.beyond(size), Insets::new(8.0, 8.0, 0.0, 0.0));
}

#[test]
fn a_wave_goes_over_the_button_and_stays_while_that_is_pressed() {
    let mut waves = Waves::default();
    assert!(!waves.pass(1.0), "there is none");
    waves.press(Point::ZERO);
    assert_eq!(seen(&waves), [(0.0, 1.0)]);
    assert!(waves.pass(GROWS / 2.0));
    assert_eq!(seen(&waves), [(0.96875, 1.0)]);
    assert!(!waves.pass(GROWS));
    assert_eq!(seen(&waves), [(1.0, 1.0)]);
}

#[test]
fn it_fades_once_the_button_is_let_go() {
    let mut waves = Waves::default();
    waves.press(Point::ZERO);
    waves.release();
    assert!(
        waves.pass(FADES / 4.0),
        "one that is let go at once is seen"
    );
    assert_eq!(seen(&waves)[0].1, 0.75);
    waves.release();
    assert!(waves.pass(FADES / 4.0), "it goes on");
    assert_eq!(seen(&waves)[0].1, 0.5);
    assert!(!waves.pass(FADES));
    assert_eq!(seen(&waves), []);
}

#[test]
fn a_new_press_lets_the_last_wave_fade() {
    let mut waves = Waves::default();
    waves.press(Point::ZERO);
    waves.pass(GROWS);
    waves.press(Point::ZERO);
    assert!(waves.pass(FADES / 2.0));
    let left: Vec<f64> = seen(&waves).into_iter().map(|(_, left)| left).collect();
    assert_eq!(left, [0.5, 1.0]);
}
