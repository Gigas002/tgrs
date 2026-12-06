use super::*;

#[test]
fn a_manual_clock_moves_only_when_told() {
    let clock = ManualClock::default();
    let start = clock.now();
    assert_eq!(clock.now(), start);
    clock.advance(Duration::from_millis(1500));
    assert_eq!(clock.now() - start, Duration::from_millis(1500));
}

#[test]
fn the_system_clock_goes_forward() {
    let clock = SystemClock;
    let first = clock.now();
    assert!(clock.now() >= first);
}
