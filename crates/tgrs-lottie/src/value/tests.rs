use super::*;

fn key(start: f32, end: f32, from: f32, to: f32) -> Key<f32> {
    Key {
        start,
        end,
        from,
        to,
        ease: Some(Ease::new([0.0, 0.0], [1.0, 1.0])),
        bend: None,
    }
}

fn near(a: impl Into<f64>, b: impl Into<f64>) -> bool {
    (a.into() - b.into()).abs() < 0.01
}

#[test]
fn a_value_is_what_it_was_before_its_first_key_and_after_its_last() {
    let value = Animated::Keys(vec![key(10.0, 20.0, 1.0, 3.0), key(20.0, 20.0, 5.0, 5.0)]);
    let at = [0.0, 10.0, 15.0, 19.0, 20.0, 99.0].map(|frame| value.at(frame));
    assert_eq!(at[..2], [1.0, 1.0]);
    assert!(near(at[2], 2.0) && near(at[3], 2.8), "{at:?}");
    assert_eq!(at[4..], [5.0, 5.0]);
    assert_eq!(Animated::Fixed(7.0).at(3.0), 7.0);
}

#[test]
fn a_held_value_jumps() {
    let mut held = key(0.0, 10.0, 1.0, 3.0);
    held.ease = None;
    let value = Animated::Keys(vec![held]);
    assert_eq!(
        [0.0, 9.0, 10.0].map(|frame| value.at(frame)),
        [1.0, 1.0, 3.0]
    );
}

#[test]
fn easing_starts_and_ends_slowly() {
    let ease = Ease::new([0.42, 0.0], [0.58, 1.0]);
    let at = [0.0, 0.25, 0.5, 0.75, 1.0].map(|x| ease.at(x));
    // As CSS' `ease-in-out`
    for (at, expected) in at.into_iter().zip([0.0, 0.129, 0.5, 0.871, 1.0]) {
        assert!(near(at, expected), "{at} is not {expected}");
    }
    assert!(
        Ease::new([0.5, 0.0], [0.5, 2.0]).at(0.8) > 1.0,
        "it may go too far"
    );
}

#[test]
fn on_a_bent_way_the_speed_is_even() {
    // Its parameter alone would be at a third of the way at a half
    let (from, to) = (Point::ZERO, Point::new(100.0, 0.0));
    let bend = Bend {
        out: Vec2::ZERO,
        into: Vec2::new(-90.0, 0.0),
    };
    for t in [0.0, 0.25, 0.5, 1.0] {
        let point = from.mix_along(&to, bend, t);
        assert!(
            (point.x - f64::from(t) * 100.0).abs() < 0.5,
            "{point:?} at {t}"
        );
    }
    let bend = Bend {
        out: Vec2::new(0.0, 50.0),
        into: Vec2::new(0.0, 50.0),
    };
    let middle = from.mix_along(&to, bend, 0.5);
    assert!(near(middle.x, 50.0) && near(middle.y, 37.5), "{middle:?}");
}

#[test]
fn lists_of_different_lengths_do_not_mix() {
    let (short, long) = (vec![1.0], vec![2.0, 3.0]);
    assert_eq!(short.mix(&long, 0.5), short);
    assert_eq!(long.mix(&vec![4.0, 5.0], 0.5), [3.0, 4.0]);
}
