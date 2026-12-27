//! Notifications, through the notification server on the session D-Bus.

use std::{
    io,
    sync::atomic::{AtomicUsize, Ordering},
};

use tgrs_i18n::t;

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

/// Notification servers may render a subset of HTML in the body.
fn escape_markup(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Shows a notification of the program `app`, with the freedesktop sound `sound`. With
/// `on_click` it returns only when the notification is gone, after calling it if that was by a
/// click; so call this where blocking is fine.
pub fn show(
    app: &str,
    summary: &str,
    body: &str,
    sound: Option<&str>,
    on_click: Option<impl FnOnce()>,
) -> io::Result<()> {
    let mut notification = notify_rust::Notification::new();
    notification
        .appname(app)
        .summary(summary)
        .body(&escape_markup(body));
    if let Some(sound) = sound {
        notification.sound_name(sound);
    }
    let clickable = on_click.and_then(|on_click| Some((on_click, Slot::take(&CLICKABLE)?)));
    if clickable.is_some() {
        notification.action("default", t!("notifier-open"));
    }
    let shown = notification.show().map_err(io::Error::other)?;
    if let Some((on_click, _slot)) = clickable {
        shown.wait_for_action(|action| {
            if action == "default" {
                on_click();
            }
        });
    }
    Ok(())
}
