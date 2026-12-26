//! TDLib proxy conversion and re-exports of neutral client auth/parameter types.

pub use tgrs_core::client::{
    Authenticator, ClientParams as TdParams, Login, Proxy, ProxyKind, TdLogging, Unattended,
};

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
