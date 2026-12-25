use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use tgrs_core::model::ClientError;

use super::*;

#[derive(Debug)]
struct FakeClock {
    now: Mutex<Instant>,
    sleeps: Mutex<Vec<Duration>>,
}

impl FakeClock {
    fn new() -> Self {
        Self {
            now: Mutex::new(Instant::now()),
            sleeps: Mutex::new(Vec::new()),
        }
    }

    fn slept(&self) -> Vec<Duration> {
        self.sleeps.lock().unwrap().clone()
    }
}

impl SchedulerClock for FakeClock {
    fn now(&self) -> Instant {
        *self.now.lock().unwrap()
    }

    fn sleep(&self, duration: Duration) -> std::pin::Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        *self.now.lock().unwrap() += duration;
        self.sleeps.lock().unwrap().push(duration);
        Box::pin(async {})
    }
}

#[test]
fn classifies_telegram_rpc_errors() {
    assert_eq!(
        classify_error(&ClientError::new(420, "FLOOD_WAIT_17")),
        RpcFailureKind::FloodWait {
            seconds: 17,
            premium: false
        }
    );
    assert_eq!(
        classify_error(&ClientError::new(420, "FLOOD_PREMIUM_WAIT_5")),
        RpcFailureKind::FloodWait {
            seconds: 5,
            premium: true
        }
    );
    assert_eq!(
        classify_error(&ClientError::new(420, "SLOWMODE_WAIT_12")),
        RpcFailureKind::SlowmodeWait { seconds: 12 }
    );
    assert_eq!(
        classify_error(&ClientError::new(400, "FILE_REFERENCE_EXPIRED")),
        RpcFailureKind::FileReferenceExpired
    );
    assert_eq!(
        classify_error(&ClientError::new(401, "AUTH_KEY_UNREGISTERED")),
        RpcFailureKind::AuthKeyInvalid
    );
    assert_eq!(
        classify_error(&ClientError::new(303, "PHONE_MIGRATE_4")),
        RpcFailureKind::MigrateDc { dc_id: 4 }
    );
    assert_eq!(
        classify_error(&ClientError::new(500, "INTERNAL")),
        RpcFailureKind::Transient
    );
    assert_eq!(
        classify_error(&ClientError::new(400, "PEER_ID_INVALID")),
        RpcFailureKind::Permanent
    );
}

#[tokio::test]
async fn flood_wait_retries_after_recorded_delay_without_real_sleep() {
    let clock = Arc::new(FakeClock::new());
    let scheduler = RequestScheduler::with_clock(clock.clone(), RetryPolicy::default());
    let calls = Arc::new(AtomicU32::new(0));

    let calls_inner = calls.clone();
    let result = scheduler
        .execute(
            "messages.sendMessage",
            RequestLane::Interactive,
            move || {
                let n = calls_inner.fetch_add(1, Ordering::SeqCst);
                async move {
                    if n == 0 {
                        Err(ClientError::new(420, "FLOOD_WAIT_4"))
                    } else {
                        Ok("sent")
                    }
                }
            },
        )
        .await;

    assert_eq!(result.unwrap(), "sent");
    assert_eq!(calls.load(Ordering::SeqCst), 2);
    assert_eq!(clock.slept(), vec![Duration::from_secs(4)]);
    let stats = scheduler.stats();
    assert_eq!(stats.attempts, 2);
    assert_eq!(stats.flood_waits, 1);
    assert_eq!(stats.flood_wait_secs_total, 4);
}

#[tokio::test]
async fn excessive_flood_wait_aborts_but_preserves_cooldown() {
    let clock = Arc::new(FakeClock::new());
    let policy = RetryPolicy {
        max_auto_flood_wait: Duration::from_secs(10),
        ..RetryPolicy::default()
    };
    let scheduler = RequestScheduler::with_clock(clock.clone(), policy);

    let err = scheduler
        .execute("messages.getHistory", RequestLane::Background, || async {
            Err::<(), _>(ClientError::new(420, "FLOOD_WAIT_300"))
        })
        .await
        .unwrap_err();
    assert_eq!(err.code, 420);
    assert!(clock.slept().is_empty());

    // Subsequent call sees the active cooldown without hitting the network.
    let second = scheduler
        .execute("messages.getHistory", RequestLane::Background, || async {
            panic!("must not invoke operation during excessive cooldown");
            #[allow(unreachable_code)]
            Ok::<(), ClientError>(())
        })
        .await
        .unwrap_err();
    assert_eq!(second.code, 420);
    assert!(second.message.contains("active cooldown"));
}

#[tokio::test]
async fn transient_errors_back_off_exponentially_and_permanent_errors_do_not_retry() {
    let clock = Arc::new(FakeClock::new());
    let scheduler = RequestScheduler::with_clock(clock.clone(), RetryPolicy::default());
    let calls = Arc::new(AtomicU32::new(0));
    let calls_inner = calls.clone();

    let ok = scheduler
        .execute("messages.getDialogs", RequestLane::Interactive, move || {
            let n = calls_inner.fetch_add(1, Ordering::SeqCst);
            async move {
                if n < 2 {
                    Err(ClientError::new(500, "INTERNAL"))
                } else {
                    Ok(42)
                }
            }
        })
        .await
        .unwrap();
    assert_eq!(ok, 42);
    assert_eq!(
        clock.slept(),
        vec![Duration::from_millis(250), Duration::from_millis(500)]
    );

    let perm_calls = Arc::new(AtomicU32::new(0));
    let perm_inner = perm_calls.clone();
    let err = scheduler
        .execute(
            "messages.sendMessage",
            RequestLane::Interactive,
            move || {
                perm_inner.fetch_add(1, Ordering::SeqCst);
                async { Err::<(), _>(ClientError::new(400, "CHAT_WRITE_FORBIDDEN")) }
            },
        )
        .await
        .unwrap_err();
    assert_eq!(err.message, "CHAT_WRITE_FORBIDDEN");
    assert_eq!(perm_calls.load(Ordering::SeqCst), 1);
}
