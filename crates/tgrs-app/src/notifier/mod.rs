//! Desktop notifications for new messages (the `notifications` feature).

use crate::settings::Notifications;
use tgrs_core::model::MessageAlert;
use tgrs_i18n::t;

#[cfg(test)]
mod tests;

/// Application name shown by the notification server.
pub const APP_NAME: &str = "tgrs";
/// Longer message texts are cut to this many characters.
const MAX_BODY_CHARS: usize = 200;

/// The notification body: the message text, or a placeholder when it is hidden.
pub fn body(alert: &MessageAlert, show_preview: bool) -> String {
    match alert.text.as_deref().filter(|_| show_preview) {
        Some(text) if text.chars().count() > MAX_BODY_CHARS => {
            let cut: String = text.chars().take(MAX_BODY_CHARS).collect();
            format!("{}…", cut.trim_end())
        }
        Some(text) => text.to_owned(),
        None => t!("notifier-new-message").to_owned(),
    }
}

/// Whether `now` falls in the quiet hours, when nothing is shown.
pub fn is_quiet(settings: &Notifications, now: jiff::civil::Time) -> bool {
    let minute = u16::try_from(i16::from(now.hour()) * 60 + i16::from(now.minute())).unwrap_or(0);
    settings
        .quiet_hours
        .is_some_and(|hours| hours.contains(minute))
}

/// The sound to play for `alert`: none for silent messages.
pub fn sound<'a>(alert: &MessageAlert, settings: &'a Notifications) -> Option<&'a str> {
    settings.sound.as_deref().filter(|_| !alert.is_silent)
}

/// The terminal's title with `unread` messages, e.g. `tgrs (3)`.
pub fn window_title(unread: i32) -> String {
    if unread > 0 {
        format!("{APP_NAME} ({unread})")
    } else {
        APP_NAME.to_owned()
    }
}

/// Shows a desktop notification in the background; failures are only
/// logged. `open` is called with the chat when it's clicked.
pub fn show(
    alert: MessageAlert,
    settings: &Notifications,
    open: impl FnOnce(i64) + Send + 'static,
) {
    let sound = sound(&alert, settings).map(str::to_owned);
    show_with_sound(alert, settings, sound, open);
}

/// Shows a desktop notification with an explicit OS sound name override (`None` suppresses the
/// OS notification daemon sound, e.g. when a theme sound is played in-app instead).
#[cfg(feature = "notifications")]
pub fn show_with_sound(
    alert: MessageAlert,
    settings: &Notifications,
    sound: Option<String>,
    open: impl FnOnce(i64) + Send + 'static,
) {
    let summary = alert.title();
    let body = body(&alert, settings.show_preview);
    let chat_id = alert.chat_id;
    let on_click = settings.open_on_click.then_some(move || open(chat_id));
    // Talking to the notification server blocks
    tokio::task::spawn_blocking(move || {
        let shown = crate::platform::notifications::show(
            APP_NAME,
            &summary,
            &body,
            sound.as_deref(),
            on_click,
        );
        if let Err(e) = shown {
            tracing::warn!("failed to show a notification: {e}");
        }
    });
}

/// Does nothing: built without the `notifications` feature.
#[cfg(not(feature = "notifications"))]
pub fn show_with_sound(
    alert: MessageAlert,
    _settings: &Notifications,
    _sound: Option<String>,
    _open: impl FnOnce(i64) + Send + 'static,
) {
    tracing::debug!(
        chat_id = alert.chat_id,
        "built without the notifications feature"
    );
}
