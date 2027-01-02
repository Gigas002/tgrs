use super::*;

#[test]
fn a_ring_grows_by_and_by_from_where_it_is() {
    let start = Instant::now();
    let at = |ms: u64| start + Duration::from_millis(ms);
    let near = |a: f32, b: f32| assert!((a - b).abs() < 1e-3, "{a} {b}");
    let mut growth = Growth::new(0.2, start);
    assert!(!growth.is_growing(start));
    near(growth.shown(at(500)), 0.2);

    growth.follow(0.6, at(1000));
    assert!(growth.is_growing(at(1000)));
    near(growth.shown(at(1000)), 0.2);
    // Half of the way
    near(growth.shown(at(1350)), 0.4);

    // There is more before it has come so far
    growth.follow(0.6, at(1350));
    growth.follow(0.8, at(1350));
    near(growth.shown(at(1350)), 0.4);
    near(growth.shown(at(1700)), 0.6);
    near(growth.shown(at(3050)), 0.8);
    assert!(!growth.is_growing(at(3050)));
    near(growth.shown(at(9000)), 0.8);
}
