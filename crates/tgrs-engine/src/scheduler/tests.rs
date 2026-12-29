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

#[tokio::test]
async fn priority_lanes_favor_interactive_over_background() {
    let clock = Arc::new(FakeClock::new());
    let policy = grammers_client::scheduler::SchedulerPolicy {
        max_in_flight: 1,
        ..Default::default()
    };
    let scheduler = RequestScheduler::with_policy(clock, policy);
    let order = Arc::new(Mutex::new(Vec::<&'static str>::new()));

    let (release_tx, release_rx) = tokio::sync::oneshot::channel::<()>();
    let release_rx = Arc::new(tokio::sync::Mutex::new(Some(release_rx)));
    let (started_tx, started_rx) = tokio::sync::oneshot::channel::<()>();
    let started_tx = Arc::new(Mutex::new(Some(started_tx)));

    let s1 = scheduler.clone();
    let blocker = tokio::spawn(async move {
        s1.execute("first", RequestLane::Background, || {
            let rx = release_rx.clone();
            let st = started_tx.clone();
            async move {
                if let Some(tx) = st.lock().unwrap().take() {
                    let _ = tx.send(());
                }
                if let Some(r) = rx.lock().await.take() {
                    let _ = r.await;
                }
                Ok::<(), ClientError>(())
            }
        })
        .await
        .unwrap();
    });

    started_rx.await.unwrap();

    let s_bg = scheduler.clone();
    let o_bg = order.clone();
    let bg = tokio::spawn(async move {
        s_bg.execute("bg", RequestLane::Background, || {
            let o = o_bg.clone();
            async move {
                o.lock().unwrap().push("background");
                Ok::<(), ClientError>(())
            }
        })
        .await
        .unwrap();
    });

    let s_int = scheduler.clone();
    let o_int = order.clone();
    let interactive = tokio::spawn(async move {
        s_int
            .execute("interactive", RequestLane::Interactive, || {
                let o = o_int.clone();
                async move {
                    o.lock().unwrap().push("interactive");
                    Ok::<(), ClientError>(())
                }
            })
            .await
            .unwrap();
    });

    // Yield briefly so both tasks enqueue behind the in-flight permit.
    for _ in 0..5 {
        tokio::task::yield_now().await;
    }
    let _ = release_tx.send(());
    blocker.await.unwrap();
    bg.await.unwrap();
    interactive.await.unwrap();

    assert_eq!(*order.lock().unwrap(), vec!["interactive", "background"]);
}
