use super::*;

const BUTTON: Bounds<Pixels> = Bounds {
    origin: Point {
        x: px(100.0),
        y: px(50.0),
    },
    size: gpui::Size {
        width: px(60.0),
        height: px(30.0),
    },
};

#[test]
fn a_wave_goes_as_far_as_the_farthest_corner() {
    assert_eq!(farthest([0.0, 0.0], [30.0, 40.0]), 50.0);
    assert_eq!(farthest([15.0, 20.0], [30.0, 40.0]), 25.0);
    assert_eq!(farthest([-10.0, 20.0], [20.0, 20.0]), 1300.0_f32.sqrt());
}

#[test]
fn it_stays_in_the_button_or_in_a_circle_there() {
    let corners = Corners::all(px(4.0));
    assert_eq!(Over::All(corners).place(BUTTON), (BUTTON, corners));
    let (middle, round) = Over::Middle(px(20.0)).place(BUTTON);
    assert_eq!(middle.origin, point(px(120.0), px(55.0)));
    assert_eq!(middle.size, size(px(20.0), px(20.0)));
    assert_eq!(round, Corners::all(px(10.0)));
    let at = point(px(-8.0), px(-8.0));
    let (beside, _) = Over::At(at, px(36.0)).place(BUTTON);
    assert_eq!(beside.origin, point(px(92.0), px(42.0)));
}

#[test]
fn nothing_is_there_unless_the_theme_wants_it() {
    let color = gpui::rgba(0xffffffff);
    let asked = |rippling| {
        Motion {
            rippling,
            ..Motion::default()
        }
        .install();
        ripple(color, px(4.0)).is_some()
    };
    assert!(asked(true));
    assert!(!asked(false));
}
