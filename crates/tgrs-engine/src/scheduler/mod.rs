//! Single flood-wait-respecting request scheduler and Telegram RPC error classifier.
//!
//! All outbound MTProto requests pass through [`crate::scheduler::RequestScheduler`] so that:
//! - Telegram `FLOOD_WAIT_X` / `FLOOD_PREMIUM_WAIT_X` backoffs are enforced once
//!   across the whole client rather than retrying aggressively and getting banned.
//! - Interactive user requests (sending messages, opening chats) can be tagged
//!   separately from background prefetch / media transfers.
//! - All timing goes through [`crate::scheduler::SchedulerClock`] so unit tests run deterministically
//!   in microseconds without sleeping.

use std::collections::HashMap;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tgrs_core::model::ClientError;

/// Scheduling priority lane for outbound Telegram requests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RequestLane {
    /// Interactive user actions (login, send message, open chat, edit/delete).
    Interactive = 0,
    /// Media download/upload chunk requests.
    Media = 1,
    /// Background sync, profile prefetch, and history backfill.
    Background = 2,
}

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

/// Classifies a Telegram [`ClientError`] by its canonical RPC error token.
pub fn classify_error(err: &ClientError) -> RpcFailureKind {
    let msg = err.message.trim();
    if let Some(secs) = parse_trailing_u64(msg, "FLOOD_PREMIUM_WAIT_") {
        return RpcFailureKind::FloodWait {
            seconds: secs.max(1),
            premium: true,
        };
    }
    if let Some(secs) = parse_trailing_u64(msg, "FLOOD_WAIT_") {
        return RpcFailureKind::FloodWait {
            seconds: secs.max(1),
            premium: false,
        };
    }
    if let Some(secs) = parse_trailing_u64(msg, "SLOWMODE_WAIT_") {
        return RpcFailureKind::SlowmodeWait {
            seconds: secs.max(1),
        };
    }
    if msg.contains("FILE_REFERENCE_EXPIRED") || msg.contains("FILE_REFERENCE_INVALID") {
        return RpcFailureKind::FileReferenceExpired;
    }
    if msg.contains("AUTH_KEY_UNREGISTERED")
        || msg.contains("AUTH_KEY_INVALID")
        || msg.contains("SESSION_REVOKED")
        || msg.contains("SESSION_EXPIRED")
        || msg.contains("USER_DEACTIVATED")
    {
        return RpcFailureKind::AuthKeyInvalid;
    }
    for prefix in [
        "PHONE_MIGRATE_",
        "NETWORK_MIGRATE_",
        "USER_MIGRATE_",
        "FILE_MIGRATE_",
        "STATS_MIGRATE_",
    ] {
        if let Some(dc) = parse_trailing_u64(msg, prefix)
            && let Ok(dc_id) = i32::try_from(dc)
        {
            return RpcFailureKind::MigrateDc { dc_id };
        }
    }
    if err.code >= 500
        || err.code == -503
        || msg.contains("TIMEOUT")
        || msg.contains("RPC_CALL_FAIL")
        || msg.contains("INTERNAL")
        || msg.contains("WORKER_BUSY")
    {
        return RpcFailureKind::Transient;
    }
    RpcFailureKind::Permanent
}

fn parse_trailing_u64(haystack: &str, prefix: &str) -> Option<u64> {
    let idx = haystack.find(prefix)?;
    let rest = &haystack[idx + prefix.len()..];
    let digits: String = rest.chars().take_while(char::is_ascii_digit).collect();
    if digits.is_empty() {
        return None;
    }
    digits.parse::<u64>().ok()
}

/// Clock and sleeper abstraction so scheduler tests never wait in real time.
pub trait SchedulerClock: Send + Sync + std::fmt::Debug {
    /// Current monotonic instant.
    fn now(&self) -> Instant;
    /// Sleeps for `duration`.
    fn sleep(&self, duration: Duration) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

/// Production clock backed by `std::time::Instant` and `tokio::time::sleep`.
#[derive(Debug, Default)]
pub struct SystemClock;

impl SchedulerClock for SystemClock {
    fn now(&self) -> Instant {
        Instant::now()
    }

    fn sleep(&self, duration: Duration) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(tokio::time::sleep(duration))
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
        Self {
            max_auto_flood_wait: Duration::from_secs(60),
            max_retries: 3,
            transient_base_delay: Duration::from_millis(250),
        }
    }
}

/// Snapshot of scheduler counters for telemetry and tests.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SchedulerStats {
    /// Total requests executed (including retries).
    pub attempts: u64,
    /// Number of flood-wait pauses honored.
    pub flood_waits: u64,
    /// Total seconds slept due to flood waits.
    pub flood_wait_secs_total: u64,
    /// Number of transient retries performed.
    pub transient_retries: u64,
}

#[derive(Debug, Default)]
struct SchedulerState {
    /// Per-method cooldown deadlines (`method -> ready_at`).
    method_cooldowns: HashMap<String, Instant>,
    /// Global cooldown applied when a severe flood wait occurs.
    global_cooldown: Option<Instant>,
    stats: SchedulerStats,
}

/// Single flood-wait-respecting scheduler shared across an `EngineClient`.
#[derive(Debug, Clone)]
pub struct RequestScheduler {
    clock: Arc<dyn SchedulerClock>,
    policy: RetryPolicy,
    state: Arc<Mutex<SchedulerState>>,
}

impl RequestScheduler {
    /// Creates a scheduler using [`SystemClock`] and [`RetryPolicy::default`].
    pub fn new() -> Self {
        Self::with_clock(Arc::new(SystemClock), RetryPolicy::default())
    }

    /// Creates a scheduler with an explicit clock and retry policy.
    pub fn with_clock(clock: Arc<dyn SchedulerClock>, policy: RetryPolicy) -> Self {
        Self {
            clock,
            policy,
            state: Arc::new(Mutex::new(SchedulerState::default())),
        }
    }

    /// Returns a snapshot of scheduler counters.
    pub fn stats(&self) -> SchedulerStats {
        self.state.lock().unwrap().stats
    }

    /// Returns remaining cooldown for `method`, if any.
    pub fn remaining_cooldown(&self, method: &str) -> Option<Duration> {
        let now = self.clock.now();
        let state = self.state.lock().unwrap();
        let method_until = state.method_cooldowns.get(method).copied();
        let until = match (method_until, state.global_cooldown) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        }?;
        until.checked_duration_since(now).filter(|d| !d.is_zero())
    }

    /// Records an external flood-wait cooldown for `method`.
    pub fn record_flood_wait(&self, method: &str, duration: Duration) {
        let until = self.clock.now() + duration;
        let mut state = self.state.lock().unwrap();
        state
            .method_cooldowns
            .entry(method.to_owned())
            .and_modify(|existing| {
                if until > *existing {
                    *existing = until;
                }
            })
            .or_insert(until);
    }

    /// Waits for `duration` by the scheduler's clock.
    pub async fn pause(&self, duration: Duration) {
        self.clock.sleep(duration).await;
    }

    /// Executes `operation` for `method` on `lane`, honoring existing cooldowns
    /// and retrying bounded flood waits / transient errors automatically.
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
        let mut retries = 0u32;
        loop {
            if let Some(wait) = self.remaining_cooldown(method) {
                if wait > self.policy.max_auto_flood_wait {
                    return Err(ClientError::new(
                        420,
                        format!("FLOOD_WAIT_{} (active cooldown)", wait.as_secs().max(1)),
                    ));
                }
                tracing::debug!(
                    method,
                    ?lane,
                    wait_ms = wait.as_millis() as u64,
                    "waiting for active flood-wait cooldown"
                );
                self.clock.sleep(wait).await;
            }

            {
                let mut state = self.state.lock().unwrap();
                state.stats.attempts += 1;
            }

            match operation().await {
                Ok(value) => return Ok(value),
                Err(err) => match classify_error(&err) {
                    RpcFailureKind::FloodWait { seconds, .. } => {
                        let wait = Duration::from_secs(seconds);
                        self.record_flood_wait(method, wait);
                        if seconds >= 30 && lane == RequestLane::Background {
                            let until = self.clock.now() + Duration::from_secs(seconds.min(10));
                            let mut state = self.state.lock().unwrap();
                            state.global_cooldown = Some(until);
                        }
                        if wait > self.policy.max_auto_flood_wait
                            || retries >= self.policy.max_retries
                        {
                            return Err(err);
                        }
                        {
                            let mut state = self.state.lock().unwrap();
                            state.stats.flood_waits += 1;
                            state.stats.flood_wait_secs_total += seconds;
                        }
                        retries += 1;
                        tracing::warn!(
                            method,
                            ?lane,
                            seconds,
                            attempt = retries,
                            "Telegram flood wait; sleeping before retry"
                        );
                        self.clock.sleep(wait).await;
                    }
                    RpcFailureKind::Transient if retries < self.policy.max_retries => {
                        let shift = retries.min(5);
                        let delay = self.policy.transient_base_delay * (1u32 << shift);
                        {
                            let mut state = self.state.lock().unwrap();
                            state.stats.transient_retries += 1;
                        }
                        retries += 1;
                        tracing::debug!(
                            method,
                            ?lane,
                            delay_ms = delay.as_millis() as u64,
                            attempt = retries,
                            "transient Telegram RPC error; backing off"
                        );
                        self.clock.sleep(delay).await;
                    }
                    _ => return Err(err),
                },
            }
        }
    }
}

impl Default for RequestScheduler {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests;
