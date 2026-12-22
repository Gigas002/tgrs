use std::{fmt, path::PathBuf};

/// TDLib parameters, resolved by the caller.
#[derive(Clone, PartialEq, Eq)]
pub struct TdParams {
    /// The Telegram API id.
    pub api_id: i32,
    /// The Telegram API hash.
    pub api_hash: String,
    /// The TDLib database directory.
    pub database_dir: PathBuf,
    /// Key the TDLib database is encrypted with; empty means unencrypted.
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

/// Leaves out the secrets: the database key, the API hash and proxy credentials.
impl fmt::Debug for TdParams {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TdParams")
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
#[derive(Debug, Clone, PartialEq, Eq)]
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

impl From<&Proxy> for tdlib_rs::types::Proxy {
    fn from(proxy: &Proxy) -> Self {
        let r#type = match &proxy.kind {
            ProxyKind::Socks5 { username, password } => {
                tdlib_rs::enums::ProxyType::Socks5(tdlib_rs::types::ProxyTypeSocks5 {
                    username: username.clone(),
                    password: password.clone(),
                })
            }
            ProxyKind::Http {
                username,
                password,
                http_only,
            } => tdlib_rs::enums::ProxyType::Http(tdlib_rs::types::ProxyTypeHttp {
                username: username.clone(),
                password: password.clone(),
                http_only: *http_only,
            }),
            ProxyKind::Mtproto { secret } => {
                tdlib_rs::enums::ProxyType::Mtproto(tdlib_rs::types::ProxyTypeMtproto {
                    secret: secret.clone(),
                })
            }
        };
        Self {
            server: proxy.server.clone(),
            port: proxy.port,
            r#type,
        }
    }
}

/// How to log in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Login {
    /// Get a code sent to this phone number (with the country calling code).
    PhoneNumber(String),
    /// Scan a QR code with a device already logged in; see
    /// [`Authenticator::confirm_link`].
    QrCode,
}

/// Answers TDLib's interactive login steps (phone number, codes, password, ...).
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
    /// TDLib rejected the last answer.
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
