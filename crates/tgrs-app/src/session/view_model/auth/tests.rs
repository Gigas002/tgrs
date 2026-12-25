use std::sync::Arc;

use tgrs_client::store::Store;

use crate::{
    bridge::{AuthPrompt, BackendEvent},
    session::{Action, Session, SessionConfig, SystemClock},
};

fn session_at(prompt: AuthPrompt) -> Session {
    let mut s = Session::new(
        Arc::new(Store::default()),
        SessionConfig::default(),
        Arc::new(SystemClock),
    );
    s.update(Action::Backend(BackendEvent::AuthPrompt(prompt)));
    s
}

#[test]
fn login_offers_qr_and_a_phone_field() {
    let vm = session_at(AuthPrompt::Login).auth_vm();
    assert!(vm.show_input && !vm.secret && !vm.show_secondary);
    assert_eq!(vm.qr_button, Some("Log in with QR Code"));
    assert!(vm.notice.contains("Unofficial"));
    assert!(vm.notice.contains("Telegram API"));
    assert!(vm.notice.contains("recover@telegram.org"));
}

#[test]
fn password_is_secret_and_registration_has_two_fields() {
    assert!(session_at(AuthPrompt::Password).auth_vm().secret);
    assert!(
        session_at(AuthPrompt::Registration)
            .auth_vm()
            .show_secondary
    );
}

#[test]
fn connecting_and_qr_show_no_field() {
    let vm = session_at(AuthPrompt::Connecting).auth_vm();
    assert!(vm.connecting && !vm.show_input);
    let vm = session_at(AuthPrompt::QrCode {
        link: "tg://login?token=x".into(),
        qr_png: vec![1],
    })
    .auth_vm();
    assert!(!vm.show_input && vm.qr.is_some_and(|(l, _)| l.starts_with("tg://")));
}

#[test]
fn errors_show_until_the_next_step() {
    let mut s = session_at(AuthPrompt::Code);
    s.update(Action::Backend(BackendEvent::AuthError("bad code".into())));
    assert_eq!(s.auth_vm().error.as_deref(), Some("bad code"));
    s.update(Action::Backend(BackendEvent::AuthPrompt(
        AuthPrompt::Password,
    )));
    assert_eq!(s.auth_vm().error, None);
}
