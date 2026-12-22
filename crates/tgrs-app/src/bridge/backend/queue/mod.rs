//! Requests run one at a time, in the order they were asked, off the frontend's loop.

use futures::future::BoxFuture;
use tokio::sync::mpsc::UnboundedSender;

#[cfg(test)]
mod tests;

type Job = BoxFuture<'static, ()>;

/// Runs jobs one after another on its own task.
#[derive(Debug, Clone)]
pub struct Queue(UnboundedSender<Job>);

impl Queue {
    /// Starts the task that runs the jobs; it ends with the last copy of the queue.
    pub fn start() -> Self {
        let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Job>();
        tokio::spawn(async move {
            while let Some(job) = rx.recv().await {
                // Its own task, so a job that panics doesn't stop the ones after it
                if let Err(e) = tokio::spawn(job).await {
                    tracing::error!("a background request failed: {e}");
                }
            }
        });
        Self(tx)
    }

    /// Runs `job` once every job queued before it is done.
    pub fn run(&self, job: impl Future<Output = ()> + Send + 'static) {
        let _ = self.0.send(Box::pin(job));
    }
}
