use super::{UserKind, UserRecord, UserStatusKind};

#[test]
fn user_status_text_and_online_flag() {
    assert!(!UserStatusKind::Empty.is_online());
    assert_eq!(UserStatusKind::Empty.status_text(), "");
    assert!(UserStatusKind::Online { expires: 100 }.is_online());
    assert_eq!(
        UserStatusKind::Online { expires: 100 }.status_text(),
        "online"
    );
    assert_eq!(UserStatusKind::Recently.status_text(), "recently");
    assert_eq!(UserStatusKind::LastWeek.status_text(), "within a week");
    assert_eq!(UserStatusKind::LastMonth.status_text(), "within a month");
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
