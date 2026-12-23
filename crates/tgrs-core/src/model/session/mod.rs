//! Your active sessions: the devices and apps logged in to your account.

use tgrs_i18n::t;

/// A device or app logged in to your account, as the session list shows it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionEntry {
    /// The session's id, to end it.
    pub id: i64,
    /// This app's own session, which logging out ends.
    pub is_current: bool,
    /// Logged in elsewhere but not yet confirmed from a known device.
    pub is_unconfirmed: bool,
    /// Waiting for the two-step verification password.
    pub is_password_pending: bool,
    /// The app and its version, e.g. `Telegram Desktop 5.6`.
    pub application: String,
    /// The device and its system, e.g. `ThinkPad · Linux 6.9`.
    pub device: String,
    /// Where it logged in from, e.g. `Berlin, Germany`; may be empty.
    pub location: String,
    /// The IP address it logged in from.
    pub ip_address: String,
    /// When it was last used; `online` for this app.
    pub last_active: String,
    /// Whether it's a phone or tablet, a browser or a computer.
    pub device_kind: DeviceKind,
}

/// What kind of device a session is on, for its icon.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DeviceKind {
    /// A phone or tablet.
    Phone,
    /// A web browser.
    Browser,
    /// A computer.
    #[default]
    Computer,
}

impl DeviceKind {
    /// The icon shown for it.
    pub fn icon(self) -> &'static str {
        match self {
            Self::Phone => "📱",
            Self::Browser => "🌐",
            Self::Computer => "💻",
        }
    }
}

/// `parts` joined with `sep`, leaving out empty ones.
pub fn join_non_empty(parts: &[&str], sep: &str) -> String {
    parts
        .iter()
        .map(|part| part.trim())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(sep)
}

impl SessionEntry {
    /// One line describing the session after its icon: the app, the device,
    /// where and when.
    pub fn summary(&self) -> String {
        let mut summary = join_non_empty(
            &[
                &self.application,
                &self.device,
                &self.location,
                &self.last_active,
            ],
            " · ",
        );
        if summary.is_empty() {
            summary = t!("session-unknown-device").to_owned();
        }
        if self.is_current {
            summary.push_str(t!("session-this-app"));
        } else if self.is_unconfirmed {
            summary.push_str(t!("session-new-unconfirmed"));
        } else if self.is_password_pending {
            summary.push_str(t!("session-waiting-for-password"));
        }
        summary
    }
}

/// A login to your account that hasn't been confirmed yet, to warn about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInAlert {
    /// The device it is on.
    pub device_model: String,
    /// Where it logged in from.
    pub location: String,
}

impl SignInAlert {
    /// The warning to show, e.g. `New sign-in on Pixel 8 from Berlin, Germany`.
    pub fn text(&self) -> String {
        let device = if self.device_model.is_empty() {
            t!("session-a-new-device")
        } else {
            &self.device_model
        };
        if self.location.is_empty() {
            t!("session-new-sign-in", device = device)
        } else {
            t!(
                "session-new-sign-in-from",
                device = device,
                location = self.location
            )
        }
    }
}
