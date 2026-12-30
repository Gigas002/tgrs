//! Conversions for active sessions and unconfirmed sign-in alerts.

use jiff::{ZonedDateTime, tz::TimeZone};
use tdlib_rs::{
    enums::{SessionDeviceType, SessionType},
    types::{Session, UnconfirmedSession},
};
use tgrs_core::model::{
    DeviceKind, SessionEntry, SignInAlert, format_timestamp_at, session::join_non_empty,
};
use tgrs_i18n::t;

fn device_kind(device_type: &SessionDeviceType) -> DeviceKind {
    match device_type {
        SessionDeviceType::Android | SessionDeviceType::Iphone | SessionDeviceType::Ipad => {
            DeviceKind::Phone
        }
        SessionDeviceType::Brave
        | SessionDeviceType::Chrome
        | SessionDeviceType::Edge
        | SessionDeviceType::Firefox
        | SessionDeviceType::Opera
        | SessionDeviceType::Safari
        | SessionDeviceType::Vivaldi => DeviceKind::Browser,
        _ => DeviceKind::Computer,
    }
}

/// Converts a TDLib [`Session`] into [`SessionEntry`].
pub fn session_entry_from_td(session: &Session) -> SessionEntry {
    let system = join_non_empty(&[&session.platform, &session.system_version], " ");
    SessionEntry {
        id: session.id,
        is_current: session.is_current,
        is_unconfirmed: session.is_unconfirmed,
        is_password_pending: session.is_password_pending,
        application: join_non_empty(
            &[&session.application_name, &session.application_version],
            " ",
        ),
        device: join_non_empty(&[&session.device_model, &system], " · "),
        location: session.location.trim().to_owned(),
        ip_address: session.ip_address.trim().to_owned(),
        last_active: if session.is_current {
            t!("status-online").to_owned()
        } else {
            format_timestamp_at(
                session.last_active_date,
                ZonedDateTime::now().date(),
                &TimeZone::system(),
            )
        },
        device_kind: device_kind(&session.device_type),
    }
}

/// Converts TDLib sessions in the order TDLib gives them.
pub fn session_entries_from_td(sessions: &[Session]) -> Vec<SessionEntry> {
    sessions.iter().map(session_entry_from_td).collect()
}

/// Converts an unconfirmed TDLib session into a [`SignInAlert`] if it is a device login.
pub fn sign_in_alert_from_td(session: &UnconfirmedSession) -> Option<SignInAlert> {
    matches!(session.r#type, SessionType::Device(_)).then(|| SignInAlert {
        device_model: session.device_model.trim().to_owned(),
        location: session.location.trim().to_owned(),
    })
}
