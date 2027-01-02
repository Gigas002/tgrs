use super::*;

#[test]
fn a_ring_is_as_long_as_there_is_something_of_what_it_shows() {
    assert!((length(0.5) - TAU * 361.0 / 720.0).abs() < 1e-9);
    assert!((length(1.0) - TAU).abs() < 1e-9);
    assert_eq!(length(7.0), length(1.0));
    assert!(length(0.0) > 0.0);
}

#[test]
fn a_ring_is_after_a_turn_where_it_was() {
    for turning in [Turning::Steady, Turning::Loaded(0.5)] {
        let [[start, length], [end, other]] = [0.0, turning.period()].map(|at| turning.arc(at));
        assert!((end - start - TAU).abs() < 1e-9, "{turning:?}");
        assert_eq!(length, other);
    }
}

#[test]
fn a_ring_grows_by_and_by_from_where_it_is() {
    let look = |part, still| Look {
        size: 44.0,
        radius: 20.0,
        line: 3.0,
        color: Color::WHITE,
        turning: Turning::Loaded(part),
        still,
    };
    let mut ring = RingWidget {
        look: look(0.2, false),
        turned: 0.0,
        growth: None,
    };
    let shows = |ring: &RingWidget, part: f32| {
        let Turning::Loaded(shown) = ring.turning() else {
            panic!("{:?}", ring.turning());
        };
        assert!((shown - part).abs() < 1e-3, "{shown} {part}");
    };
    shows(&ring, 0.2);
    ring.becomes(look(0.6, false));
    shows(&ring, 0.2);
    // Half of the way
    ring.passes(0.35);
    shows(&ring, 0.4);
    // There is more before it has come so far; another color is nothing new
    ring.becomes(look(0.8, false));
    let mut red = look(0.8, false);
    red.color = Color::from_rgb8(255, 0, 0);
    ring.passes(0.35);
    ring.becomes(red);
    shows(&ring, 0.6);
    ring.passes(1.4);
    shows(&ring, 0.8);

    ring.becomes(look(1.0, true));
    shows(&ring, 1.0);
}
