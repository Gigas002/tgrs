use jiff::{civil::date, tz::TimeZone};

use super::{UserKind, UserRecord, UserStatusKind};

#[test]
fn user_status_text_and_online_flag() {
    let today = date(2026, 3, 2);
    let tz = TimeZone::UTC;
    assert!(!UserStatusKind::Empty.is_online());
    assert_eq!(UserStatusKind::Empty.status_text_at(today, &tz), "");
    assert!(UserStatusKind::Online { expires: 100 }.is_online());
    assert_eq!(
        UserStatusKind::Online { expires: 100 }.status_text_at(today, &tz),
        "online"
    );
    assert_eq!(
        UserStatusKind::Recently.status_text_at(today, &tz),
        "recently"
    );
    assert_eq!(
        UserStatusKind::LastWeek.status_text_at(today, &tz),
        "within a week"
    );
    assert_eq!(
        UserStatusKind::LastMonth.status_text_at(today, &tz),
        "within a month"
    );
    assert_eq!(
        UserStatusKind::Offline {
            was_online: 1_772_442_000,
        }
        .status_text_at(today, &tz),
        "09:00"
    );
}

#[test]
fn user_full_name_trims_empty_parts() {
    let user = UserRecord {
        id: 1,
        first_name: "Ada".to_owned(),
        last_name: String::new(),
        kind: UserKind::Regular,
        ..UserRecord::default()
    };
    assert_eq!(user.full_name(), "Ada");
}
