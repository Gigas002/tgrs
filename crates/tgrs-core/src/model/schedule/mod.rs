//! Backend-neutral scheduled message specs and local message stash (`#51`).

use super::message::MessageEntry;

/// Telegram MTProto sentinel for sending a message when the peer comes online.
pub const SEND_WHEN_ONLINE: i32 = 0x7fff_fffe;

/// When a scheduled message should be delivered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScheduleSpec {
    /// Deliver at an exact Unix timestamp (seconds).
    At(i32),
    /// Deliver automatically when the recipient comes online (private chats).
    WhenOnline,
}

impl ScheduleSpec {
    /// Converts into Telegram's TL `schedule_date` integer.
    pub const fn tl_schedule_date(self) -> i32 {
        match self {
            Self::At(ts) => ts,
            Self::WhenOnline => SEND_WHEN_ONLINE,
        }
    }
}

/// One queued scheduled message in a chat.
#[derive(Debug, Clone, PartialEq)]
pub struct ScheduledMessageEntry {
    /// Underlying message payload.
    pub message: MessageEntry,
    /// Scheduled delivery timestamp (`SEND_WHEN_ONLINE` when send-when-online).
    pub schedule_date: i32,
}

/// A draft stashed locally for later recall (offline, per-chat).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StashedMessage {
    /// Chat this draft was stashed from.
    pub chat_id: i64,
    /// Raw composer text.
    pub text: String,
    /// Unix timestamp when it was stashed.
    pub created_at: i32,
}

/// Parses human schedule strings into a [`ScheduleSpec`]:
/// - `"online"` / `"when online"` -> [`ScheduleSpec::WhenOnline`]
/// - `"+<N>m"`, `"+<N>h"`, `"+<N>d"` (e.g. `"+15m"`, `"+2h"`, `"+1d"`) -> `At(now_unix + delta)`
/// - `"HH:MM"` -> next occurrence of `HH:MM` UTC after `now_unix`
/// - `"YYYY-MM-DD HH:MM"` -> exact UTC timestamp
pub fn parse_schedule_input(input: &str, now_unix: i64) -> Option<ScheduleSpec> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower == "online" || lower == "when online" {
        return Some(ScheduleSpec::WhenOnline);
    }
    if let Some(rest) = lower.strip_prefix('+')
        && rest.len() >= 2
        && let Some(last_ch) = rest.chars().next_back()
    {
        let split_at = rest.len() - last_ch.len_utf8();
        let (num_str, unit) = rest.split_at(split_at);
        let value: i64 = num_str.parse().ok()?;
        if value <= 0 {
            return None;
        }
        let mult = match unit {
            "m" => 60,
            "h" => 3_600,
            "d" => 86_400,
            _ => return None,
        };
        let ts = now_unix.checked_add(value.checked_mul(mult)?)?;
        return i32::try_from(ts).ok().map(ScheduleSpec::At);
    }
    if let Some((hh, mm)) = trimmed.split_once(':')
        && !trimmed.contains('-')
        && !trimmed.contains(' ')
    {
        let hour: i8 = hh.parse().ok()?;
        let minute: i8 = mm.parse().ok()?;
        if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) {
            return None;
        }
        let now_ts = jiff::Timestamp::from_second(now_unix).ok()?;
        let today = now_ts.to_zoned_datetime(jiff::tz::TimeZone::UTC).date();
        let dt = today.at(hour, minute, 0, 0);
        let mut target = jiff::tz::Offset::UTC.to_timestamp(dt).ok()?.as_second();
        if target <= now_unix {
            target += 86_400;
        }
        return i32::try_from(target).ok().map(ScheduleSpec::At);
    }
    if let Some((date_part, time_part)) = trimmed.split_once(' ') {
        let mut d = date_part.split('-');
        let year: i16 = d.next()?.parse().ok()?;
        let month: i8 = d.next()?.parse().ok()?;
        let day: i8 = d.next()?.parse().ok()?;
        if d.next().is_some() {
            return None;
        }
        let (hh, mm) = time_part.split_once(':')?;
        let hour: i8 = hh.parse().ok()?;
        let minute: i8 = mm.parse().ok()?;
        if !(0..=23).contains(&hour) || !(0..=59).contains(&minute) {
            return None;
        }
        let dt = jiff::civil::Date::new(year, month, day)
            .ok()?
            .at(hour, minute, 0, 0);
        let ts = jiff::tz::Offset::UTC.to_timestamp(dt).ok()?.as_second();
        return i32::try_from(ts).ok().map(ScheduleSpec::At);
    }
    None
}

#[cfg(test)]
mod tests;
