mod pinned_order {
    use crate::model::{PinMoveError, move_pinned};

    #[test]
    fn a_pinned_chat_swaps_with_its_neighbour() {
        assert_eq!(move_pinned(&[1, 2, 3], 2, true), Ok(vec![2, 1, 3]));
        assert_eq!(move_pinned(&[1, 2, 3], 2, false), Ok(vec![1, 3, 2]));
        assert_eq!(move_pinned(&[1, 2], 2, true), Ok(vec![2, 1]));
    }

    #[test]
    fn ends_and_unpinned_chats_stay_put() {
        assert_eq!(move_pinned(&[1, 2, 3], 1, true), Err(PinMoveError::AtEdge));
        assert_eq!(move_pinned(&[1, 2, 3], 3, false), Err(PinMoveError::AtEdge));
        assert_eq!(move_pinned(&[1], 1, false), Err(PinMoveError::AtEdge));
        assert_eq!(move_pinned(&[1, 2], 9, true), Err(PinMoveError::NotPinned));
        assert_eq!(move_pinned(&[], 9, false), Err(PinMoveError::NotPinned));
    }
}

mod timestamps {
    use jiff::ZonedDateTime;
    use jiff::civil::{Date, date};
    use jiff::tz::TimeZone;

    use crate::model::message::{format_short_timestamp_on, format_timestamp_on};

    const TODAY: Date = date(2026, 3, 2);

    /// `y-m-d h:m` at UTC+3, so the date is the local one, not UTC's.
    fn at(y: i16, m: i8, d: i8, hour: i8, minute: i8) -> ZonedDateTime {
        date(y, m, d)
            .at(hour, minute, 0, 0)
            .to_zoned_datetime(TimeZone::fixed(jiff::tz::offset(3)))
            .unwrap()
    }

    #[test]
    fn full_timestamps_name_today_and_yesterday() {
        assert_eq!(format_timestamp_on(&at(2026, 3, 2, 0, 5), TODAY), "00:05");
        assert_eq!(
            format_timestamp_on(&at(2026, 3, 1, 23, 59), TODAY),
            "Yesterday 23:59"
        );
        assert_eq!(
            format_timestamp_on(&at(2026, 2, 28, 9, 0), TODAY),
            "2026-02-28 09:00"
        );
        // Yesterday across a month end, February's 28th.
        assert_eq!(
            format_timestamp_on(&at(2026, 2, 28, 9, 0), date(2026, 3, 1)),
            "Yesterday 09:00"
        );
    }

    #[test]
    fn short_timestamps_use_the_weekday_within_a_week() {
        assert_eq!(
            format_short_timestamp_on(&at(2026, 3, 2, 8, 30), TODAY),
            "08:30"
        );
        assert_eq!(
            format_short_timestamp_on(&at(2026, 3, 1, 8, 30), TODAY),
            "Sun"
        );
        assert_eq!(
            format_short_timestamp_on(&at(2026, 2, 24, 8, 30), TODAY),
            "Tue"
        );
        assert_eq!(
            format_short_timestamp_on(&at(2026, 2, 23, 8, 30), TODAY),
            "2026-02-23"
        );
        // A clock that ran ahead (a message "from tomorrow") shows the date.
        assert_eq!(
            format_short_timestamp_on(&at(2026, 3, 3, 8, 30), TODAY),
            "2026-03-03"
        );
    }
}
