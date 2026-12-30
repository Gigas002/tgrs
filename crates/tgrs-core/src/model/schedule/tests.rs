use super::*;

#[test]
fn schedule_parser_handles_online_relative_time_and_datetime() {
    // 2026-01-01 10:00:00 UTC
    let now = 1_767_261_600i64;

    assert_eq!(
        parse_schedule_input("online", now),
        Some(ScheduleSpec::WhenOnline)
    );
    assert_eq!(
        parse_schedule_input("When Online", now),
        Some(ScheduleSpec::WhenOnline)
    );
    assert_eq!(
        ScheduleSpec::WhenOnline.tl_schedule_date(),
        SEND_WHEN_ONLINE
    );

    assert_eq!(
        parse_schedule_input("+15m", now),
        Some(ScheduleSpec::At((now + 900) as i32))
    );
    assert_eq!(
        parse_schedule_input("+2h", now),
        Some(ScheduleSpec::At((now + 7200) as i32))
    );
    assert_eq!(
        parse_schedule_input("+1d", now),
        Some(ScheduleSpec::At((now + 86_400) as i32))
    );

    // Later today: 14:30 UTC
    assert_eq!(
        parse_schedule_input("14:30", now),
        Some(ScheduleSpec::At((now + 4 * 3600 + 1800) as i32))
    );
    // Already passed today: 09:00 UTC rolls to tomorrow
    assert_eq!(
        parse_schedule_input("09:00", now),
        Some(ScheduleSpec::At((now + 23 * 3600) as i32))
    );
    // Explicit UTC date + time
    assert_eq!(
        parse_schedule_input("2026-01-02 10:00", now),
        Some(ScheduleSpec::At((now + 86_400) as i32))
    );

    assert_eq!(parse_schedule_input("", now), None);
    assert_eq!(parse_schedule_input("+0m", now), None);
    assert_eq!(parse_schedule_input("25:99", now), None);
    assert_eq!(parse_schedule_input("nonsense", now), None);
}
