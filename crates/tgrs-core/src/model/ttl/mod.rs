//! Timed mute durations, message auto-delete TTLs, account self-destruct TTLs, and
//! per-message read-receipt participants (`#49`).

use tgrs_i18n::t;

use super::notification_settings::MUTE_FOREVER;

/// Preset mute durations for a chat (`1h`, `8h`, `2d`, `Forever`, `Unmute`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MuteDuration {
    /// Unmute immediately (`0` seconds).
    Unmute,
    /// Mute for 1 hour (`3600` seconds).
    OneHour,
    /// Mute for 8 hours (`28_800` seconds).
    EightHours,
    /// Mute for 2 days (`172_800` seconds).
    TwoDays,
    /// Mute indefinitely.
    Forever,
}

impl MuteDuration {
    /// All preset choices in menu order.
    pub const ALL: [Self; 5] = [
        Self::OneHour,
        Self::EightHours,
        Self::TwoDays,
        Self::Forever,
        Self::Unmute,
    ];

    /// Duration in seconds (`0` for unmute, [`MUTE_FOREVER`] for indefinite mute).
    pub const fn seconds(self) -> i32 {
        match self {
            Self::Unmute => 0,
            Self::OneHour => 3_600,
            Self::EightHours => 28_800,
            Self::TwoDays => 172_800,
            Self::Forever => MUTE_FOREVER,
        }
    }

    /// Localized display label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Unmute => t!("ttl-mute-unmute"),
            Self::OneHour => t!("ttl-mute-1h"),
            Self::EightHours => t!("ttl-mute-8h"),
            Self::TwoDays => t!("ttl-mute-2d"),
            Self::Forever => t!("ttl-mute-forever"),
        }
    }
}

/// Auto-delete history timer preset (per-chat or global default).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoDeleteTtl {
    /// Disabled (`0` seconds).
    Off,
    /// 24 hours (`86_400` seconds).
    OneDay,
    /// 7 days (`604_800` seconds).
    OneWeek,
    /// 31 days (`2_678_400` seconds).
    OneMonth,
}

impl AutoDeleteTtl {
    /// All standard Telegram Desktop presets.
    pub const ALL: [Self; 4] = [Self::Off, Self::OneDay, Self::OneWeek, Self::OneMonth];

    /// Duration in seconds.
    pub const fn seconds(self) -> i32 {
        match self {
            Self::Off => 0,
            Self::OneDay => 86_400,
            Self::OneWeek => 604_800,
            Self::OneMonth => 2_678_400,
        }
    }

    /// Localized display label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Off => t!("ttl-auto-delete-off"),
            Self::OneDay => t!("ttl-auto-delete-1d"),
            Self::OneWeek => t!("ttl-auto-delete-1w"),
            Self::OneMonth => t!("ttl-auto-delete-1m"),
        }
    }
}

/// Account self-destruct inactivity period (in days), matching official Telegram Desktop options.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccountTtlDays {
    /// 1 month (30 days).
    Months1,
    /// 3 months (90 days).
    Months3,
    /// 6 months (180 days).
    Months6,
    /// 12 months (365 days).
    Months12,
    /// 18 months (548 days).
    Months18,
    /// 24 months (730 days).
    Months24,
}

impl AccountTtlDays {
    /// All standard Telegram account inactivity TTL presets.
    pub const ALL: [Self; 6] = [
        Self::Months1,
        Self::Months3,
        Self::Months6,
        Self::Months12,
        Self::Months18,
        Self::Months24,
    ];

    /// Duration in days as expected by Telegram's `AccountDaysTTL`.
    pub const fn days(self) -> i32 {
        match self {
            Self::Months1 => 30,
            Self::Months3 => 90,
            Self::Months6 => 180,
            Self::Months12 => 365,
            Self::Months18 => 548,
            Self::Months24 => 730,
        }
    }

    /// Localized display label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Months1 => t!("ttl-account-1m"),
            Self::Months3 => t!("ttl-account-3m"),
            Self::Months6 => t!("ttl-account-6m"),
            Self::Months12 => t!("ttl-account-12m"),
            Self::Months18 => t!("ttl-account-18m"),
            Self::Months24 => t!("ttl-account-24m"),
        }
    }
}

/// One member who read an outgoing group message, with the Unix read timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadParticipant {
    /// Reader's Telegram user identifier.
    pub user_id: i64,
    /// Unix timestamp (seconds) when the user read the message.
    pub read_date: i32,
}

#[cfg(test)]
mod tests;
