//! Conversions for user status and birthdate formatting from TDLib types.

use tdlib_rs::{enums::UserStatus, types::Birthdate};
use tgrs_core::model::format_timestamp;

/// When a user was last seen, e.g. `online` or `recently`; empty if unknown.
pub fn user_status_text(status: &UserStatus) -> String {
    match status {
        UserStatus::Empty => String::new(),
        UserStatus::Online(_) => "online".to_owned(),
        UserStatus::Offline(offline) => format_timestamp(offline.was_online),
        UserStatus::Recently(_) => "recently".to_owned(),
        UserStatus::LastWeek(_) => "within a week".to_owned(),
        UserStatus::LastMonth(_) => "within a month".to_owned(),
    }
}

/// A birthday as `day.month` or `day.month.year`.
pub fn birthdate_text(date: &Birthdate) -> String {
    if date.year > 0 {
        format!("{:02}.{:02}.{}", date.day, date.month, date.year)
    } else {
        format!("{:02}.{:02}", date.day, date.month)
    }
}
