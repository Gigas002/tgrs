use super::*;

const TAKES: [Duration; 2] = [Duration::from_millis(200), Duration::from_millis(1000)];

/// What `presence` shows once `now` was there at every one of `times`, in milliseconds.
fn after<'a>(
    presence: &'a mut Presence<u8>,
    start: Instant,
    now: Option<u8>,
    times: &[u64],
) -> Option<(&'a u8, f32)> {
    for time in times {
        presence.follow(now, start + Duration::from_millis(*time), TAKES);
    }
    presence.shown()
}

#[test]
fn it_comes_and_goes_by_and_by() {
    let start = Instant::now();
    let mut presence = Presence::default();
    assert_eq!(after(&mut presence, start, None, &[0]), None);
    assert!(!presence.is_moving());
    // However long ago it was last looked at
    assert_eq!(
        after(&mut presence, start, Some(1), &[5000]),
        Some((&1, 0.0))
    );
    assert!(presence.is_moving() && presence.is_there());
    assert_eq!(
        after(&mut presence, start, Some(1), &[5100]),
        Some((&1, 0.5))
    );
    assert_eq!(
        after(&mut presence, start, Some(1), &[5300]),
        Some((&1, 1.0))
    );
    assert!(!presence.is_moving());
    // Another thing in its place is there at once
    assert_eq!(
        after(&mut presence, start, Some(2), &[6000]),
        Some((&2, 1.0))
    );

    assert_eq!(after(&mut presence, start, None, &[7000]), Some((&2, 1.0)));
    assert!(presence.is_moving() && !presence.is_there());
    assert_eq!(after(&mut presence, start, None, &[7500]), Some((&2, 0.5)));
    // It turns where it is
    assert_eq!(
        after(&mut presence, start, Some(3), &[7500]),
        Some((&3, 0.5))
    );
    assert_eq!(
        after(&mut presence, start, Some(3), &[7600]),
        Some((&3, 1.0))
    );
    assert_eq!(after(&mut presence, start, None, &[7600, 9000]), None);
    assert!(!presence.is_moving());
}

#[test]
fn without_time_it_is_there_at_once() {
    let now = Instant::now();
    let mut presence = Presence::default();
    presence.follow(Some(1), now, [Duration::ZERO; 2]);
    assert_eq!(presence.shown(), Some((&1, 1.0)));
    assert!(!presence.is_moving());
    presence.follow(None, now, [Duration::ZERO; 2]);
    assert_eq!(presence.shown(), None);
    assert!(!presence.is_moving());
}
