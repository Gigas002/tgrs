//! Single flood-wait-respecting request scheduler and Telegram RPC error classifier.
//!
//! Delegates scheduling, 3-lane priority concurrency gating (`Interactive` > `Media` >
//! `Background`), per-method/global cooldown enforcement, and error classification to
//! [`grammers_client::scheduler::RequestScheduler`].

use std::future::Future;
use std::sync::Arc;
use std::time::Duration;

use grammers_client::scheduler as gs;
use tgrs_core::model::ClientError;

pub use gs::{RequestLane, SchedulerClock, SchedulerStats, SystemClock};

/// Structured classification of a Telegram RPC error message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RpcFailureKind {
    /// Rate limit: caller must wait at least `seconds` before retrying.
    FloodWait {
        /// Wait duration requested by Telegram.
        seconds: u64,
        /// True for `FLOOD_PREMIUM_WAIT_X`.
        premium: bool,
    },
    /// Per-chat slowmode wait.
    SlowmodeWait {
        /// Wait duration in seconds.
        seconds: u64,
    },
    /// Cached `file_reference` expired and must be refreshed from the source message.
    FileReferenceExpired,
    /// Session/auth key is no longer valid and requires re-login.
    AuthKeyInvalid,
    /// Account or file lives on a different datacenter.
    MigrateDc {
        /// Target datacenter id.
        dc_id: i32,
    },
    /// Transient server/network issue eligible for bounded backoff retry.
    Transient,
    /// Permanent application/validation error (do not retry automatically).
    Permanent,
}

/// Classifies a Telegram [`ClientError`] by delegating to
/// [`grammers_client::scheduler::classify_code_and_message`].
pub fn classify_error(err: &ClientError) -> RpcFailureKind {
    match gs::classify_code_and_message(err.code, &err.message) {
        gs::RpcFailureKind::FloodWait { seconds } => RpcFailureKind::FloodWait {
            seconds,
            premium: false,
        },
        gs::RpcFailureKind::FloodPremiumWait { seconds } => RpcFailureKind::FloodWait {
            seconds,
            premium: true,
        },
        gs::RpcFailureKind::SlowmodeWait { seconds } => RpcFailureKind::SlowmodeWait { seconds },
        gs::RpcFailureKind::FileReferenceExpired => RpcFailureKind::FileReferenceExpired,
        gs::RpcFailureKind::AuthKeyInvalid => RpcFailureKind::AuthKeyInvalid,
        gs::RpcFailureKind::MigrateDc { dc_id } => RpcFailureKind::MigrateDc { dc_id },
        gs::RpcFailureKind::Transient => RpcFailureKind::Transient,
        gs::RpcFailureKind::Permanent => RpcFailureKind::Permanent,
    }
}

/// Retry and flood-wait bounds enforced by [`RequestScheduler`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetryPolicy {
    /// Maximum flood-wait duration the scheduler will automatically wait out.
    /// Waits longer than this return the error to the caller immediately while
    /// still recording the cooldown so subsequent calls don't spam the DC.
    pub max_auto_flood_wait: Duration,
    /// Maximum automatic retry attempts for flood-wait or transient errors.
    pub max_retries: u32,
    /// Base backoff for transient 5xx/timeout errors (doubles per retry).
    pub transient_base_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        let base = gs::SchedulerPolicy::default();
        Self {
            max_auto_flood_wait: base.max_auto_flood_wait,
            max_retries: base.max_retries,
            transient_base_delay: base.transient_base_delay,
        }
    }
}

impl From<RetryPolicy> for gs::SchedulerPolicy {
    fn from(policy: RetryPolicy) -> Self {
        Self {
            max_auto_flood_wait: policy.max_auto_flood_wait,
            max_retries: policy.max_retries,
            transient_base_delay: policy.transient_base_delay,
            ..Self::default()
        }
    }
}

/// Adapter letting [`ClientError`] participate in [`grammers_client::scheduler::RequestScheduler`].
#[derive(Debug)]
struct ScheduledClientError(ClientError);

impl gs::SchedulableError for ScheduledClientError {
    fn classify(&self) -> gs::RpcFailureKind {
        gs::classify_code_and_message(self.0.code, &self.0.message)
    }

    fn active_cooldown(wait_secs: u64) -> Self {
        Self(ClientError::new(
            420,
            format!("FLOOD_WAIT_{} (active cooldown)", wait_secs.max(1)),
        ))
    }
}

/// Single flood-wait-respecting, 3-lane priority scheduler shared across an `EngineClient`.
#[derive(Debug, Clone)]
pub struct RequestScheduler {
    inner: gs::RequestScheduler,
}

impl RequestScheduler {
    /// Creates a scheduler using [`SystemClock`] and [`RetryPolicy::default`].
    pub fn new() -> Self {
        Self {
            inner: gs::RequestScheduler::new(),
        }
    }

    /// Creates a scheduler with an explicit clock and retry policy.
    pub fn with_clock(clock: Arc<dyn SchedulerClock>, policy: RetryPolicy) -> Self {
        Self {
            inner: gs::RequestScheduler::with_clock(clock, policy.into()),
        }
    }

    /// Creates a scheduler with an explicit clock and full `grammers` [`gs::SchedulerPolicy`]
    /// (including `max_in_flight` priority concurrency bounds).
    pub fn with_policy(clock: Arc<dyn SchedulerClock>, policy: gs::SchedulerPolicy) -> Self {
        Self {
            inner: gs::RequestScheduler::with_clock(clock, policy),
        }
    }

    /// Returns a snapshot of scheduler counters.
    pub fn stats(&self) -> SchedulerStats {
        self.inner.stats()
    }

    /// Returns remaining cooldown for `method`, if any.
    pub fn remaining_cooldown(&self, method: &str) -> Option<Duration> {
        self.inner.remaining_cooldown(method)
    }

    /// Records an external flood-wait cooldown for `method`.
    pub fn record_flood_wait(&self, method: &str, duration: Duration) {
        self.inner.record_flood_wait(method, duration);
    }

    /// Waits for `duration` by the scheduler's clock.
    pub async fn pause(&self, duration: Duration) {
        self.inner.pause(duration).await;
    }

    /// Executes `operation` for `method` on `lane`, honoring priority lane ordering,
    /// existing cooldowns, and bounded flood-wait / transient retries.
    pub async fn execute<T, F, Fut>(
        &self,
        method: &str,
        lane: RequestLane,
        mut operation: F,
    ) -> Result<T, ClientError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ClientError>>,
    {
        self.inner
            .execute(method, lane, || {
                let fut = operation();
                async move { fut.await.map_err(ScheduledClientError) }
            })
            .await
            .map_err(|e| e.0)
    }
}

impl Default for RequestScheduler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
