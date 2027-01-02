use super::*;

/// Where it begins and ends, in turns.
fn ends(seconds: f64) -> [f64; 2] {
    let [start, length] = arc(seconds);
    [start, (start + length).fract()]
}

#[test]
fn a_ring_grows_and_shrinks_within_its_bounds() {
    let lengths = [0.0, 0.5, 1.0, 1.5, 2.0, 2.5, 2.999_999].map(|at| arc(at)[1]);
    let middle = f64::midpoint(ARCS[0], ARCS[1]);
    let [least, most] = ARCS;
    for (length, due) in lengths
        .iter()
        .zip([least, least, middle, most, most, middle, least])
    {
        assert!((length - due).abs() < 1e-3, "{lengths:?}");
    }
}

#[test]
fn nothing_jumps_when_a_breath_or_all_of_them_are_over() {
    let apart = |one: f64, other: f64| {
        let apart = (one - other).abs();
        apart.min(1.0 - apart)
    };
    for at in [BREATH, 5.0 * BREATH, PERIOD] {
        let [before, after] = [at - 1e-6, at % PERIOD].map(ends);
        assert!(apart(before[0], after[0]) < 1e-4, "{at}");
        assert!(apart(before[1], after[1]) < 1e-4, "{at}");
    }
}
