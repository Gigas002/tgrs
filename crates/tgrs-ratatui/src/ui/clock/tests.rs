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

#[test]
fn a_manual_clock_keeps_its_day() {
    let day = jiff::civil::date(2026, 3, 2);
    let clock = ManualClock::on(day);
    clock.advance(Duration::from_secs(3 * 24 * 3600));
    assert_eq!(clock.today(), day);
}
