use std::{sync::Arc, time::Duration};

use tgrs_client::{CodeSent, LoginDetails, store::Store};

use crate::{
    bridge::{AuthAnswer, AuthPrompt, BackendCommand, BackendEvent},
    session::{
        Action, Input, Session, SessionConfig, SystemClock, auth::AuthStep, test_support::Harness,
    },
    theme::sign_in::Layout,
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
fn login_starts_with_welcome_and_advances_to_phone_and_country_picker() {
    let mut s = session_at(AuthPrompt::Login);
    let welcome = s.auth_vm();
    assert!(welcome.welcome && !welcome.show_input && !welcome.can_go_back);
    assert!(welcome.notice.contains("Unofficial"));
    assert!(welcome.notice.contains("Telegram API"));
    assert!(welcome.notice.contains("recover@telegram.org"));

    s.update(Action::AuthStart);
    let vm = s.auth_vm();
    assert!(vm.show_input && !vm.secret && !vm.show_secondary && vm.can_go_back);
    assert_eq!(vm.qr_button, Some("Log in with QR Code"));
    let country = vm.country.expect("phone step has country picker");
    assert!(!country.open);

    s.update(Action::ToggleAuthCountryPicker);
    s.update(Action::SetAuthCountryQuery("azer".into()));
    let picker = s.auth_vm().country.unwrap();
    assert!(picker.open);
    assert_eq!(picker.matches.len(), 1);
    assert_eq!(picker.matches[0].iso2, "AZ");

    s.update(Action::PickAuthCountry("AZ"));
    let after = s.auth_vm().country.unwrap();
    assert!(!after.open);
    assert!(after.selected_label.contains("+994"));
}

#[test]
fn closing_the_countries_goes_back_to_the_number() {
    let mut s = session_at(AuthPrompt::Login);
    s.update(Action::AuthStart);
    for closes in [Action::ToggleAuthCountryPicker, Action::Dismiss] {
        let opened = s.update(Action::ToggleAuthCountryPicker);
        assert_eq!(opened.focus, Some(Input::AuthCountrySearch));
        let closed = s.update(closes);
        assert!(!s.auth_vm().country.unwrap().open);
        assert_eq!(closed.focus, Some(Input::Auth));
    }
}

#[test]
fn the_words_belong_to_the_themes_layout() {
    let mut s = session_at(AuthPrompt::QrCode {
        link: "tg://login?token=x".into(),
    });
    assert_eq!(s.auth_vm().title, "Scan QR Code");
    assert!(s.auth_vm().steps.is_empty());
    s.config.sign_in.layout = Layout::Page;
    s.config.sign_in.numbered_steps = true;
    assert_eq!(s.auth_vm().title, "Scan From Mobile Telegram");
    assert_eq!(s.auth_vm().steps.len(), 3);
    s.update(Action::AuthUsePhone);
    let phone = s.auth_vm();
    assert_eq!(phone.title, "Your Phone Number");
    assert_eq!(phone.hint.lines().count(), 2);
    assert_eq!(phone.submit, "Next");
    assert_eq!(phone.qr_button, Some("Quick log in using QR code"));
    assert!(phone.steps.is_empty());
}

#[test]
fn qr_can_switch_to_phone_when_backend_supports_detours() {
    let mut s = session_at(AuthPrompt::QrCode {
        link: "tg://login?token=x".into(),
    });
    s.update(Action::Backend(BackendEvent::AuthDetails(LoginDetails {
        leaves_qr: true,
        ..LoginDetails::default()
    })));
    let vm = s.auth_vm();
    assert!(!vm.show_input && vm.qr.is_some_and(|qr| qr.link().starts_with("tg://")));
    assert_eq!(vm.phone_button, Some("Log in by phone number"));

    s.update(Action::AuthUsePhone);
    assert!(s.auth_vm().show_input);
    s.update(Action::SetAuthInput("+15551234567".into()));
    let fx = s.update(Action::SubmitAuth);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::Auth(AuthAnswer::Phone(p))] if p == "+15551234567"
    ));
}

#[test]
fn a_renewed_qr_code_leaves_the_page_alone() {
    let code = |token: u8| {
        let link = format!("tg://login?token={token}");
        Action::Backend(BackendEvent::AuthPrompt(AuthPrompt::QrCode { link }))
    };
    let mut s = session_at(AuthPrompt::Login);
    s.update(code(1));
    s.update(Action::AuthUsePhone);
    s.update(Action::ToggleAuthCountryPicker);
    s.update(Action::SetAuthCountryQuery("azer".into()));
    let fx = s.update(code(2));
    assert_eq!((fx.inputs.len(), fx.focus), (0, None), "the search goes on");
    assert_eq!(s.auth_vm().country.unwrap().matches.len(), 1);

    s.update(Action::AuthBack);
    assert!(s.auth_vm().welcome);
    s.update(code(3));
    assert!(s.auth_vm().welcome, "nobody asked for the code again");
    s.update(Action::AuthStart);
    assert_eq!(s.auth_vm().step, AuthStep::Qr);
}

#[test]
fn a_refused_number_stays_to_be_corrected() {
    let link = "tg://login?token=x".into();
    for prompt in [AuthPrompt::QrCode { link }, AuthPrompt::Login] {
        let mut s = session_at(prompt.clone());
        s.update(Action::AuthUsePhone);
        s.update(Action::SetAuthInput("+1555".into()));
        let fx = s.update(Action::SubmitAuth);
        let sent = BackendCommand::Auth(AuthAnswer::Phone("+1555".into()));
        assert_eq!(fx.commands, [sent]);
        assert_eq!(s.auth_vm().step, AuthStep::Phone, "nothing else was asked");

        let refused = BackendEvent::AuthError("PHONE_NUMBER_INVALID".into());
        s.update(Action::Backend(refused));
        // Without a QR code to stay with, Telegram asks again
        if prompt == AuthPrompt::Login {
            s.update(Action::Backend(BackendEvent::AuthPrompt(prompt)));
        }
        let vm = s.auth_vm();
        assert_eq!(vm.step, AuthStep::Phone);
        assert_eq!(vm.error.as_deref(), Some("PHONE_NUMBER_INVALID"));
        assert_eq!(s.auth.input, "+1555");
    }
}

#[test]
fn another_number_isnt_taken_for_its_code() {
    let mut s = session_at(AuthPrompt::Code);
    s.update(Action::AuthBack);
    s.update(Action::SetAuthInput("+15551234567".into()));
    s.update(Action::SubmitAuth);
    s.update(Action::Backend(BackendEvent::AuthPrompt(AuthPrompt::Code)));
    assert_eq!(s.auth_vm().step, AuthStep::Code);
    assert_eq!(s.auth.input, "");
}

/// Nobody is signed in and there is no connection, with a theme that starts at once.
fn early_session() -> Session {
    let mut s = session_at(AuthPrompt::Connecting);
    s.auth.style.start_at_once = true;
    assert_eq!(s.auth_vm().step, AuthStep::Connecting, "maybe signed in");
    let details = LoginDetails {
        leaves_qr: true,
        ..Default::default()
    };
    s.update(Action::Backend(BackendEvent::SignInNeeded(details)));
    s
}

fn asks_to_log_in(s: &mut Session) -> Vec<BackendCommand> {
    let login = BackendEvent::AuthPrompt(AuthPrompt::Login);
    s.update(Action::Backend(login)).commands
}

#[test]
fn signing_in_can_start_without_a_connection() {
    let mut s = early_session();
    assert!(s.auth_vm().welcome);
    let none: [BackendCommand; 0] = [];
    assert_eq!(s.update(Action::AuthStart).commands, none);
    let waiting = s.auth_vm();
    assert!(waiting.step == AuthStep::Qr && waiting.qr_waits && waiting.qr.is_none());
    assert!(waiting.phone_button.is_some());

    let wanted = [BackendCommand::Auth(AuthAnswer::QrCode)];
    assert_eq!(asks_to_log_in(&mut s), wanted);
    assert!(s.auth_vm().qr_waits, "Telegram has yet to send it");
    let link = "tg://login?token=x".into();
    let code = BackendEvent::AuthPrompt(AuthPrompt::QrCode { link });
    s.update(Action::Backend(code));
    let there = s.auth_vm();
    assert!(there.step == AuthStep::Qr && there.qr.is_some() && !there.qr_waits);
}

#[test]
fn the_way_back_is_the_layouts() {
    let steps = |layout| {
        let mut s = early_session();
        s.auth.style.layout = layout;
        s.update(Action::AuthStart);
        s.update(Action::AuthUsePhone);
        let mut back = || {
            s.update(Action::AuthBack);
            s.auth_vm().step
        };
        [back(), back()]
    };
    assert_eq!(steps(Layout::Page), [AuthStep::Qr, AuthStep::Welcome]);
    assert_eq!(steps(Layout::Card), [AuthStep::Welcome; 2]);

    let mut s = early_session();
    s.update(Action::AuthStart);
    s.update(Action::AuthBack);
    assert_eq!(s.auth_vm().step, AuthStep::Phone, "the card's");
}

#[test]
fn a_code_that_isnt_wanted_anymore_changes_nothing() {
    let mut s = early_session();
    s.update(Action::AuthStart);
    s.update(Action::AuthUsePhone);
    s.update(Action::SetAuthInput("+1555".into()));
    assert_eq!(asks_to_log_in(&mut s), []);
    assert_eq!(s.auth_vm().step, AuthStep::Phone);
    assert_eq!(s.auth.input, "+1555", "typed without a connection");

    // Asked for with one, and left before it was there
    s.update(Action::UseQrLogin);
    s.update(Action::AuthUsePhone);
    let link = "tg://login?token=x".into();
    let code = BackendEvent::AuthPrompt(AuthPrompt::QrCode { link });
    s.update(Action::Backend(code));
    assert_eq!(s.auth_vm().step, AuthStep::Phone);
}

#[test]
fn a_number_given_without_a_connection_is_sent_once_there_is_one() {
    let number = |s: &mut Session, text: &str| {
        s.update(Action::AuthUsePhone);
        s.update(Action::SetAuthInput(text.into()));
        assert_eq!(s.update(Action::SubmitAuth).commands, []);
        assert_eq!(s.auth_vm().step, AuthStep::Phone);
    };
    let mut s = early_session();
    number(&mut s, "+15551234567");
    let sent = AuthAnswer::Phone("+15551234567".into());
    assert_eq!(asks_to_log_in(&mut s), [BackendCommand::Auth(sent)]);
    s.update(Action::Backend(BackendEvent::AuthPrompt(AuthPrompt::Code)));
    assert!(s.auth_vm().hint.contains("+1 555"));

    let mut s = early_session();
    number(&mut s, "+15551234567");
    s.update(Action::SetAuthInput("+1555123456".into()));
    assert_eq!(asks_to_log_in(&mut s), [], "they are correcting it");
    assert_eq!(s.auth.input, "+1555123456");
}

#[test]
fn without_the_themes_wish_nothing_starts_before_the_connection() {
    let mut s = early_session();
    s.auth.style.start_at_once = false;
    assert_eq!(s.auth_vm().step, AuthStep::Connecting);
    assert_eq!(asks_to_log_in(&mut s), []);
    assert!(s.auth_vm().welcome);
    s.update(Action::AuthStart);
    assert_eq!(s.auth_vm().step, AuthStep::Phone);
}

#[test]
fn code_step_offers_sms_resend_and_back_to_phone() {
    let mut s = session_at(AuthPrompt::Login);
    s.update(Action::AuthStart);
    s.update(Action::SetAuthInput("+15551234567".into()));
    s.update(Action::SubmitAuth);
    s.update(Action::Backend(BackendEvent::AuthDetails(LoginDetails {
        code: Some(CodeSent {
            length: 5,
            by_app: true,
            ..CodeSent::default()
        }),
        ..LoginDetails::default()
    })));
    s.update(Action::Backend(BackendEvent::AuthPrompt(AuthPrompt::Code)));
    let vm = s.auth_vm();
    assert!(vm.can_go_back);
    assert_eq!(vm.resend_button, Some("Send code via SMS"));
    assert!(vm.hint.contains("5-digit") && vm.hint.contains("+1 555 123 4567"));
    s.update(Action::SetAuthInput("4477".into()));
    assert_eq!(s.auth_vm().hint, vm.hint, "the code isn't the number");

    let fx = s.update(Action::ResendCode);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::Auth(AuthAnswer::ResendCode)]
    ));

    s.update(Action::AuthBack);
    assert!(s.auth_vm().country.is_some());
    assert_eq!(s.auth.input, "+1 555 123 4567");
}

#[test]
fn password_shows_hint_and_registration_has_two_fields() {
    let mut s = session_at(AuthPrompt::Password);
    s.update(Action::Backend(BackendEvent::AuthDetails(LoginDetails {
        password_hint: Some("favorite cat".into()),
        ..LoginDetails::default()
    })));
    let vm = s.auth_vm();
    assert!(vm.secret && vm.can_go_back);
    assert!(vm.hint.contains("favorite cat"));

    assert!(
        session_at(AuthPrompt::Registration)
            .auth_vm()
            .show_secondary
    );
}

#[test]
fn a_page_says_what_telegram_desktop_does() {
    let mut s = session_at(AuthPrompt::Login);
    s.config.sign_in.layout = Layout::Page;
    s.auth.last_phone = "+1 555 123 4567".into();
    let mut at = |prompt, details| {
        s.update(Action::Backend(BackendEvent::AuthDetails(details)));
        s.update(Action::Backend(BackendEvent::AuthPrompt(prompt)));
        s.auth_vm()
    };
    let sent = |code| LoginDetails {
        code: Some(code),
        ..LoginDetails::default()
    };

    let by_app = at(
        AuthPrompt::Code,
        sent(CodeSent {
            by_app: true,
            ..CodeSent::default()
        }),
    );
    assert_eq!((&*by_app.title, by_app.submit), ("+1 555 123 4567", "Next"));
    assert_eq!(by_app.strong, Some("via Telegram"));
    assert!(by_app.hint.contains("was sent via Telegram to your other"));
    let by_sms = at(AuthPrompt::Code, sent(CodeSent::default()));
    assert!(by_sms.hint.contains("an activation code to your phone"));
    assert_eq!((by_sms.strong, by_sms.resend_button), (None, None));
    let by_email = at(
        AuthPrompt::EmailCode,
        sent(CodeSent {
            email: Some("a***@example.com".into()),
            ..CodeSent::default()
        }),
    );
    assert!(by_email.hint.contains("check your email a***@example.com"));

    let password = at(
        AuthPrompt::Password,
        LoginDetails {
            password_hint: Some("favorite cat".into()),
            ..LoginDetails::default()
        },
    );
    assert_eq!(password.title, "Cloud password check");
    assert_eq!(password.note.as_deref(), Some("Hint: favorite cat"));
    assert!(!password.hint.contains("favorite cat"));
    assert_eq!(password.submit, "Submit");
    let unhinted = at(AuthPrompt::Password, LoginDetails::default());
    assert_eq!(unhinted.note, None);
    let name = at(AuthPrompt::Registration, LoginDetails::default());
    assert_eq!((&*name.title, name.submit), ("Your Info", "Sign Up"));
}

#[test]
fn connecting_shows_no_field() {
    let vm = session_at(AuthPrompt::Connecting).auth_vm();
    assert!(vm.connecting && !vm.show_input && !vm.can_go_back);
}

#[test]
fn an_answer_is_given_once() {
    let mut s = session_at(AuthPrompt::Login);
    s.update(Action::AuthStart);
    let answers = |s: &mut Session, text: &str| {
        s.update(Action::SetAuthInput(text.into()));
        // As in a double click
        let mut give = || s.update(Action::SubmitAuth).commands.len();
        [give(), give()]
    };
    assert_eq!(answers(&mut s, "+15551234567"), [1, 0]);
    assert_eq!(answers(&mut s, "+15551234568"), [1, 0], "another number");
    s.update(Action::Backend(BackendEvent::AuthPrompt(AuthPrompt::Code)));
    assert_eq!(answers(&mut s, "12345"), [1, 0]);
    assert_eq!(answers(&mut s, "12346"), [0, 0], "it would be the password");
    s.update(Action::Backend(BackendEvent::AuthError("wrong".into())));
    s.update(Action::Backend(BackendEvent::AuthPrompt(AuthPrompt::Code)));
    assert_eq!(answers(&mut s, "12346"), [1, 0]);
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

#[test]
fn a_page_counts_down_to_a_call_and_asks_for_it() {
    let mut h = Harness::new();
    h.act(Action::Backend(BackendEvent::AuthPrompt(AuthPrompt::Login)));
    h.session.config.sign_in.layout = Layout::Page;
    h.session.auth.style.layout = Layout::Page;
    let sent = |call_after| {
        let code = CodeSent {
            length: 5,
            call_after,
            ..CodeSent::default()
        };
        Action::Backend(BackendEvent::AuthDetails(LoginDetails {
            code: Some(code),
            ..LoginDetails::default()
        }))
    };
    h.act(sent(Some(60)));
    h.act(Action::Backend(BackendEvent::AuthPrompt(AuthPrompt::Code)));
    let says = |h: &Harness| h.session.auth_vm().call.unwrap_or_default();
    assert_eq!(says(&h), "Telegram will call you in 1:00");
    let second = Duration::from_secs(1);
    assert_eq!(h.session.next_change(), Some(second));
    h.wait(second);
    assert_eq!(says(&h), "Telegram will call you in 0:59");

    // Whoever went back to the number isn't called
    h.act(Action::AuthBack);
    assert_eq!((says(&h), h.session.next_change()), (String::new(), None));
    h.act(Action::Backend(BackendEvent::AuthPrompt(AuthPrompt::Code)));
    h.passes(second * 59);
    let asked = h.act(Action::TimePassed).commands;
    let resend = [BackendCommand::Auth(AuthAnswer::ResendCode)];
    assert_eq!(asked, resend);
    assert_eq!(says(&h), "Requesting a call from Telegram...");
    h.act(sent(None));
    assert_eq!(says(&h), "Telegram dialed your number");
}
