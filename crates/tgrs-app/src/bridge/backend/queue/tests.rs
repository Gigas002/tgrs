use super::*;
use std::sync::{Arc, Mutex};

fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .unwrap()
}

#[test]
fn jobs_run_in_the_order_they_were_queued() {
    runtime().block_on(async {
        let queue = Queue::start();
        let log = Arc::new(Mutex::new(Vec::new()));
        let (go, wait) = tokio::sync::oneshot::channel::<()>();
        let (done, finished) = tokio::sync::oneshot::channel::<()>();
        let first = Arc::clone(&log);
        queue.run(async move {
            wait.await.unwrap();
            first.lock().unwrap().push(1);
        });
        let second = Arc::clone(&log);
        queue.run(async move {
            second.lock().unwrap().push(2);
            done.send(()).unwrap();
        });
        go.send(()).unwrap();
        finished.await.unwrap();
        assert_eq!(*log.lock().unwrap(), [1, 2]);
    });
}

#[test]
fn a_job_that_panics_doesnt_stop_the_next() {
    runtime().block_on(async {
        let queue = Queue::start();
        let (done, finished) = tokio::sync::oneshot::channel::<()>();
        queue.run(async { panic!("on purpose") });
        queue.run(async move { done.send(()).unwrap() });
        finished.await.unwrap();
    });
}
