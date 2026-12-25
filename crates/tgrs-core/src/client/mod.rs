//! Backend-neutral client configuration, authentication, capabilities, and update notifications.

use std::{fmt, path::PathBuf};

use crate::model::{MessageAlert, SignInAlert};

/// Which Telegram backend engine runs the session.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum BackendKind {
    /// TDLib (`tgrs-tdlib`).
    #[default]
    Tdlib,
    /// Native Rust MTProto engine (`tgrs-engine` on our `grammers`).
    Grammers,
}

impl BackendKind {
    /// Canonical lowercase name used in `config.toml` and logs.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Tdlib => "tdlib",
            Self::Grammers => "grammers",
        }
    }
}

impl fmt::Display for BackendKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

/// What optional features a compiled Telegram backend supports.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BackendCapabilities {
    /// Which backend reported these capabilities.
    pub backend: BackendKind,
    /// Supports end-to-end encrypted secret chats (TDLib only; omitted in `tgrs-engine`).
    pub secret_chats: bool,
    /// Supports fetching and reporting official sponsored messages in channels.
    pub sponsored_messages: bool,
    /// Supports TDLib's dedicated C log file configuration.
    pub tdlib_logging: bool,
    /// Supports QR-code sign-in.
    pub qr_login: bool,
    /// Supports email-verification login step.
    pub email_login: bool,
    /// Supports cloud password (2FA) sign-in.
    pub two_factor: bool,
    /// Supports local storage usage statistics and cache clearing.
    pub storage_stats: bool,
    /// Supports SOCKS5 proxy connections.
    pub proxy_socks5: bool,
    /// Supports HTTP proxy connections.
    pub proxy_http: bool,
    /// Supports MTProto proxy connections.
    pub proxy_mtproto: bool,
}

/// Parameters resolved by the caller to start a Telegram backend client.
#[derive(Clone, PartialEq, Eq)]
pub struct ClientParams {
    /// Selected backend engine.
    pub backend: BackendKind,
    /// The Telegram API id.
    pub api_id: i32,
    /// The Telegram API hash.
    pub api_hash: String,
    /// The backend database directory.
    pub database_dir: PathBuf,
    /// Key the database/session is encrypted with; empty means unencrypted.
    pub database_encryption_key: String,
    /// Keep information about files between restarts.
    pub use_file_database: bool,
    /// Keep users, groups, channels and secret chats between restarts.
    pub use_chat_info_database: bool,
    /// Keep chats and messages between restarts.
    pub use_message_database: bool,
    /// Telegram's test servers: separate accounts, for development.
    pub use_test_dc: bool,
    /// IETF language tag of the system language.
    pub system_language_code: String,
    /// The device model reported to Telegram.
    pub device_model: String,
    /// The operating system version reported to Telegram.
    pub system_version: String,
    /// The application version reported to Telegram.
    pub application_version: String,
    /// A proxy to Telegram.
    pub proxy: Option<Proxy>,
}

/// Leaves out secrets: the database key, the API hash and proxy credentials.
impl fmt::Debug for ClientParams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ClientParams")
            .field("backend", &self.backend)
            .field("api_id", &self.api_id)
            .field("api_hash", &"<redacted>")
            .field("database_dir", &self.database_dir)
            .field(
                "database_encrypted",
                &!self.database_encryption_key.is_empty(),
            )
            .field("use_file_database", &self.use_file_database)
            .field("use_chat_info_database", &self.use_chat_info_database)
            .field("use_message_database", &self.use_message_database)
            .field("use_test_dc", &self.use_test_dc)
            .field("system_language_code", &self.system_language_code)
            .field("device_model", &self.device_model)
            .field("system_version", &self.system_version)
            .field("application_version", &self.application_version)
            .field(
                "proxy",
                &self
                    .proxy
                    .as_ref()
                    .map(|p| format!("{}:{}", p.server, p.port)),
            )
            .finish()
    }
}

/// TDLib's own log, separate from the application log.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TdLogging {
    /// 0 fatal to 5 verbose.
    pub verbosity_level: i32,
    /// The log file.
    pub path: PathBuf,
    /// Also redirect stderr to the log.
    pub redirect_stderr: bool,
}

/// A proxy to Telegram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Proxy {
    /// Its host.
    pub server: String,
    /// Its port.
    pub port: i32,
    /// Its protocol, with credentials.
    pub kind: ProxyKind,
}

/// A proxy's protocol and credentials.
///
/// Redacts passwords and MTProto secrets in [`fmt::Debug`].
#[derive(Clone, PartialEq, Eq)]
pub enum ProxyKind {
    /// SOCKS5.
    Socks5 {
        /// User name; may be empty.
        username: String,
        /// Password; may be empty.
        password: String,
    },
    /// HTTP.
    Http {
        /// User name; may be empty.
        username: String,
        /// Password; may be empty.
        password: String,
        /// The proxy supports only HTTP requests.
        http_only: bool,
    },
    /// MTProto.
    Mtproto {
        /// Hex-encoded secret.
        secret: String,
    },
}

impl fmt::Debug for ProxyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Socks5 { username, password } => f
                .debug_struct("Socks5")
                .field("username", username)
                .field(
                    "password",
                    &if password.is_empty() {
                        ""
                    } else {
                        "<redacted>"
                    },
                )
                .finish(),
            Self::Http {
                username,
                password,
                http_only,
            } => f
                .debug_struct("Http")
                .field("username", username)
                .field(
                    "password",
                    &if password.is_empty() {
                        ""
                    } else {
                        "<redacted>"
                    },
                )
                .field("http_only", http_only)
                .finish(),
            Self::Mtproto { secret } => f
                .debug_struct("Mtproto")
                .field("secret", &if secret.is_empty() { "" } else { "<redacted>" })
                .finish(),
        }
    }
}

/// How to log in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Login {
    /// Get a code sent to this phone number (with the country calling code).
    PhoneNumber(String),
    /// Scan a QR code with a device already logged in; see [`Authenticator::confirm_link`].
    QrCode,
}

/// Answers interactive login steps (phone number, codes, password, ...).
///
/// The library has no terminal of its own; the binary decides how to ask.
pub trait Authenticator {
    /// Whether anyone is there to answer. When not (the window closed, or there is no
    /// terminal), the client closes instead of asking.
    fn can_answer(&self) -> bool {
        true
    }
    /// How to log in.
    fn login(&mut self) -> Login;
    /// The code Telegram sent.
    fn code(&mut self) -> String;
    /// The email address to send a code to.
    fn email_address(&mut self) -> String;
    /// The code sent to the email address.
    fn email_code(&mut self) -> String;
    /// The two-step verification password.
    fn password(&mut self) -> String;
    /// First and last name for a new account.
    fn registration(&mut self) -> (String, String);
    /// The login has to be confirmed with this link on another device,
    /// usually by scanning it as a QR code. A new link replaces an expired one.
    fn confirm_link(&mut self, link: &str);
    /// Telegram rejected the last answer.
    fn report_error(&mut self, message: &str);
}

/// Answers nothing: signs in only when the database holds a session already.
#[derive(Debug, Clone, Copy, Default)]
pub struct Unattended;

impl Authenticator for Unattended {
    fn can_answer(&self) -> bool {
        false
    }

    fn login(&mut self) -> Login {
        Login::PhoneNumber(String::new())
    }

    fn code(&mut self) -> String {
        String::new()
    }

    fn email_address(&mut self) -> String {
        String::new()
    }

    fn email_code(&mut self) -> String {
        String::new()
    }

    fn password(&mut self) -> String {
        String::new()
    }

    fn registration(&mut self) -> (String, String) {
        (String::new(), String::new())
    }

    fn confirm_link(&mut self, _link: &str) {}

    fn report_error(&mut self, message: &str) {
        tracing::error!("signing in: {message}");
    }
}

/// What changed in the [`crate::store::Store`], for the UI to react to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Notification {
    /// Chats were added, reordered or changed (rate limited).
    ChatListChanged,
    /// A new message arrived in the open chat (sent or received).
    OpenChatMessageAdded(i64),
    /// A message in the open chat changed in place, e.g. its reactions.
    OpenChatMessageChanged(i64),
    /// A message in the open chat was pinned or unpinned.
    OpenChatPinsChanged,
    /// A topic of the open forum chat changed, or a message arrived in one.
    OpenChatTopicsChanged,
    /// A message to notify the user about.
    NewMessage(MessageAlert),
    /// Someone logged in to your account and the session isn't confirmed yet.
    NewSignIn(SignInAlert),
    /// A followed download progressed or finished.
    TransferChanged(i32),
    /// Someone in the open chat started or stopped typing, recording, ...
    OpenChatActivityChanged,
    /// The number of unread messages in unmuted chats of the main chat list.
    UnreadCountChanged(i32),
}

#[cfg(test)]
mod tests;
