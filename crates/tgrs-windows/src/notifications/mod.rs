//! Notifications: Windows' toasts.

use std::io;

/// Shows a notification of the program `app`, with the sound `sound`. A click on it isn't
/// noticed, so `_on_click` is never called.
pub fn show(
    app: &str,
    summary: &str,
    body: &str,
    sound: Option<&str>,
    _on_click: Option<impl FnOnce()>,
) -> io::Result<()> {
    let mut notification = notify_rust::Notification::new();
    notification.appname(app).summary(summary).body(body);
    if let Some(sound) = sound {
        notification.sound_name(sound);
    }
    notification.show().map_err(io::Error::other)?;
    Ok(())
}
