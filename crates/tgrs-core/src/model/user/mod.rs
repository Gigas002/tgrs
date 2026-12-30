//! Backend-neutral user and presence types.

use jiff::{civil::Date, tz::TimeZone};
use tgrs_i18n::t;

use super::{MediaFile, message::format_timestamp_at};

/// Online / last-seen presence for a Telegram user.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UserStatusKind {
    /// Status is unknown or unset.
    #[default]
    Empty,
    /// Currently online (until Unix timestamp `expires`, if known).
    Online {
        /// Unix timestamp when online status expires.
        expires: i32,
    },
    /// Offline, last seen at Unix timestamp `was_online`.
    Offline {
        /// Unix timestamp of last activity.
        was_online: i32,
    },
    /// Last seen recently.
    Recently,
    /// Last seen within a week.
    LastWeek,
    /// Last seen within a month.
    LastMonth,
}

impl UserStatusKind {
    /// Whether the user is currently online.
    pub fn is_online(self) -> bool {
        matches!(self, Self::Online { .. })
    }

    /// Human-readable status text (e.g. `online`, `recently`, or formatted timestamp)
    /// as seen on `today` in `tz`.
    pub fn status_text_at(self, today: Date, tz: &TimeZone) -> String {
        match self {
            Self::Empty => String::new(),
            Self::Online { .. } => t!("status-online").to_owned(),
            Self::Offline { was_online } => format_timestamp_at(was_online, today, tz),
            Self::Recently => t!("status-recently").to_owned(),
            Self::LastWeek => t!("status-within-a-week").to_owned(),
            Self::LastMonth => t!("status-within-a-month").to_owned(),
        }
    }
}

/// Kind of Telegram user account.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum UserKind {
    /// Regular person account.
    #[default]
    Regular,
    /// Automated bot account.
    Bot,
    /// Deleted account.
    Deleted,
    /// Unknown account type.
    Unknown,
}

/// Backend-neutral cached user record.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserRecord {
    /// User identifier.
    pub id: i64,
    /// First name.
    pub first_name: String,
    /// Last name.
    pub last_name: String,
    /// Active usernames (primary first).
    pub active_usernames: Vec<String>,
    /// Editable username (for the logged-in user), empty if none.
    pub editable_username: String,
    /// Phone number if visible.
    pub phone_number: String,
    /// Online / last-seen presence.
    pub status: UserStatusKind,
    /// Account kind.
    pub kind: UserKind,
    /// Small profile photo file for incoming message avatars, if known.
    pub photo: Option<MediaFile>,
}

impl UserRecord {
    /// Full display name (`first_name last_name`, trimmed).
    pub fn full_name(&self) -> String {
        format!("{} {}", self.first_name, self.last_name)
            .trim()
            .to_owned()
    }
}

/// Backend-neutral cached full info for a user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserFullRecord {
    /// User bio text.
    pub bio: String,
    /// Bot description (non-empty for bots).
    pub bot_description: String,
    /// Formatted birthdate (`DD.MM` or `DD.MM.YYYY`), if set.
    pub birthdate: Option<String>,
}

#[cfg(test)]
mod tests;
