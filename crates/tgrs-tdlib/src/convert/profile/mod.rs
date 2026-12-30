//! Conversions for user status and birthdate formatting from TDLib types.

use jiff::{ZonedDateTime, tz::TimeZone};
use tdlib_rs::{enums::UserStatus, types::Birthdate};
use tgrs_core::model::format_timestamp_at;
use tgrs_i18n::t;

/// When a user was last seen, e.g. `online` or `recently`; empty if unknown.
pub fn user_status_text(status: &UserStatus) -> String {
    match status {
        UserStatus::Empty => String::new(),
        UserStatus::Online(_) => t!("status-online").to_owned(),
        UserStatus::Offline(offline) => format_timestamp_at(
            offline.was_online,
            ZonedDateTime::now().date(),
            &TimeZone::system(),
        ),
        UserStatus::Recently(_) => t!("status-recently").to_owned(),
        UserStatus::LastWeek(_) => t!("status-within-a-week").to_owned(),
        UserStatus::LastMonth(_) => t!("status-within-a-month").to_owned(),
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
