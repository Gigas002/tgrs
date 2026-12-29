//! Notifications: Windows' toasts.

use std::{
    io,
    sync::atomic::{AtomicUsize, Ordering},
};

use notify_rust::NotificationResponse;

#[cfg(test)]
mod tests;

/// Notifications waiting for a click at most; later ones aren't clickable, so a flood of
/// messages doesn't hold a thread each.
const MAX_CLICKABLE: usize = 8;
static CLICKABLE: AtomicUsize = AtomicUsize::new(0);

/// One of the notifications that wait for a click, until it is dropped.
struct Slot<'a>(&'a AtomicUsize);

impl<'a> Slot<'a> {
    /// None when [`MAX_CLICKABLE`] are `taken`.
    fn take(taken: &'a AtomicUsize) -> Option<Self> {
        taken
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n < MAX_CLICKABLE).then_some(n + 1)
            })
            .ok()
            .map(|_| Self(taken))
    }
}

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

/// Whether `response` means the user clicked or activated the toast.
fn is_click(response: &NotificationResponse) -> bool {
    matches!(
        response,
        NotificationResponse::Default | NotificationResponse::Action(_)
    )
}

/// Shows a Windows toast notification of the program `app`, with the sound `sound`.
///
/// With `on_click`, waits for activation or dismissal (up to [`MAX_CLICKABLE`] concurrent
/// waiters) and calls `on_click` if the user clicked the toast; call this where blocking is
/// fine.
pub fn show(
    app: &str,
    summary: &str,
    body: &str,
    sound: Option<&str>,
    on_click: Option<impl FnOnce()>,
) -> io::Result<()> {
    let mut notification = notify_rust::Notification::new();
    notification.appname(app).summary(summary).body(body);
    if let Some(sound) = sound {
        notification.sound_name(sound);
    }
    let clickable = on_click.and_then(|on_click| Some((on_click, Slot::take(&CLICKABLE)?)));
    let shown = notification.show().map_err(io::Error::other)?;
    if let Some((on_click, _slot)) = clickable
        && let Err(err) = shown.wait_for_response(|response: &NotificationResponse| {
            if is_click(response) {
                on_click();
            }
        })
    {
        tracing::debug!("failed to await Windows toast response: {err}");
    }
    Ok(())
}
