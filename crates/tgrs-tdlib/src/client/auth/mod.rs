//! TDLib proxy conversion and re-exports of neutral client auth/parameter types.

pub use tgrs_core::client::{
    Authenticator, ClientParams as TdParams, CodeSent, Detour, Login, LoginDetails, Proxy,
    ProxyKind, TdLogging, Unattended,
};

use tdlib_rs::enums::{AuthenticationCodeType as CodeType, AuthorizationState};

/// How many digits a code of this kind has, or 0 if it isn't made of digits.
fn code_length(code: &CodeType) -> i32 {
    match code {
        CodeType::TelegramMessage(sent) => sent.length,
        CodeType::Sms(sent) => sent.length,
        CodeType::Call(sent) => sent.length,
        CodeType::MissedCall(sent) => sent.length,
        CodeType::Fragment(sent) => sent.length,
        CodeType::FirebaseAndroid(sent) => sent.length,
        CodeType::FirebaseIos(sent) => sent.length,
        CodeType::SmsWord(_) | CodeType::SmsPhrase(_) | CodeType::FlashCall(_) => 0,
    }
}

/// What the screens that sign in may know in `state`. TDLib takes no phone number while it waits
/// for a QR code to be scanned, so `leaves_qr` stays off.
pub(super) fn login_details(state: &AuthorizationState) -> LoginDetails {
    let mut details = LoginDetails::default();
    match state {
        AuthorizationState::WaitCode(wait) => {
            let info = &wait.code_info;
            let calls = matches!(info.next_type, Some(CodeType::Call(_)));
            details.code = Some(CodeSent {
                length: usize::try_from(code_length(&info.r#type)).unwrap_or_default(),
                by_app: matches!(info.r#type, CodeType::TelegramMessage(_)),
                call_after: u32::try_from(info.timeout).ok().filter(|_| calls),
                email: None,
            });
        }
        AuthorizationState::WaitEmailCode(wait) => {
            let info = &wait.code_info;
            details.code = Some(CodeSent {
                length: usize::try_from(info.length).unwrap_or_default(),
                email: Some(info.email_address_pattern.clone()),
                ..CodeSent::default()
            });
        }
        AuthorizationState::WaitPassword(wait) => {
            details.password_hint =
                Some(wait.password_hint.clone()).filter(|hint| !hint.is_empty());
        }
        _ => {}
    }
    details
}

/// Converts a backend-neutral [`Proxy`] into a TDLib proxy descriptor.
pub(super) fn td_proxy(proxy: &Proxy) -> tdlib_rs::types::Proxy {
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
    tdlib_rs::types::Proxy {
        server: proxy.server.clone(),
        port: proxy.port,
        r#type,
    }
}
