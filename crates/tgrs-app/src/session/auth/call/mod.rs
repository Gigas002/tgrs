//! The call with a code that Telegram is asked for when nobody has typed the one it sent.

#[cfg(test)]
mod tests;

use std::time::{Duration, Instant};

use tgrs_i18n::t;

/// How far that is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Call {
    /// Telegram is asked for it at that time.
    In {
        /// Then.
        until: Instant,
        /// How many seconds are told to be left.
        told: u32,
    },
    /// Telegram was asked.
    Asked,
    /// It says that it calls.
    Made,
}

impl Call {
    /// Telegram can be asked for it `seconds` after `now`.
    pub fn after(seconds: u32, now: Instant) -> Self {
        Self::In {
            until: now + Duration::from_secs(seconds.into()),
            told: seconds,
        }
    }

    /// How long until what is told of it changes.
    pub fn next_change(self, now: Instant) -> Option<Duration> {
        let Self::In { until, told } = self else {
            return None;
        };
        let after = Duration::from_secs(told.saturating_sub(1).into());
        let left = until.saturating_duration_since(now);
        Some(left.saturating_sub(after))
    }

    /// Counts down to `now`; `true` if it is time to ask Telegram.
    pub fn pass(&mut self, now: Instant) -> bool {
        let Self::In { until, told } = self else {
            return false;
        };
        let left = until.saturating_duration_since(now);
        let started = u64::from(left.subsec_nanos() > 0);
        *told = u32::try_from(left.as_secs() + started).unwrap_or(u32::MAX);
        let due = *told == 0;
        if due {
            *self = Self::Asked;
        }
        due
    }

    /// What is told of it.
    pub fn says(self) -> String {
        match self {
            Self::In { told, .. } => {
                let left = i32::try_from(told).unwrap_or(i32::MAX);
                t!(
                    "auth-page-call",
                    time = tgrs_core::model::format_duration(left)
                )
            }
            Self::Asked => t!("auth-page-call-asked").to_owned(),
            Self::Made => t!("auth-page-call-made").to_owned(),
        }
    }
}
