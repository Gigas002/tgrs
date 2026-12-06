//! The time, as a port: the UI reads it through a [`Clock`] it is given, so tests move it
//! by hand instead of waiting, and know what day it is.

use jiff::{ZonedDateTime, civil::Date};
use std::{
    fmt::Debug,
    sync::Mutex,
    time::{Duration, Instant},
};

/// Where the time comes from.
pub trait Clock: Debug + Send + Sync {
    /// Now.
    fn now(&self) -> Instant;
    /// Today, in the local time zone: timestamps are shown against it.
    fn today(&self) -> Date;
}

/// The system's monotonic clock.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn today(&self) -> Date {
        ZonedDateTime::now().date()
    }
}

/// A clock that stands still until it is moved; its day doesn't change.
#[derive(Debug)]
pub struct ManualClock {
    start: Instant,
    elapsed: Mutex<Duration>,
    today: Date,
}

impl Default for ManualClock {
    /// Stands at the moment it's made, on the system's today.
    fn default() -> Self {
        Self::on(ZonedDateTime::now().date())
    }
}

impl ManualClock {
    /// Stands at the moment it's made, on `today`.
    pub fn on(today: Date) -> Self {
        Self {
            start: Instant::now(),
            elapsed: Mutex::new(Duration::ZERO),
            today,
        }
    }

    /// Moves the clock `by` forward.
    pub fn advance(&self, by: Duration) {
        *self.elapsed.lock().unwrap() += by;
    }
}

impl Clock for ManualClock {
    fn now(&self) -> Instant {
        self.start + *self.elapsed.lock().unwrap()
    }

    fn today(&self) -> Date {
        self.today
    }
}

#[cfg(test)]
mod tests;
