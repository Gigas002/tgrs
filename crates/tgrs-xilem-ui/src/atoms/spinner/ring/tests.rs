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
