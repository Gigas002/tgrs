use tokio::sync::mpsc::unbounded_channel;

use super::*;

/// An authenticator, and what it tells the frontend.
fn authenticator() -> (ChannelAuthenticator, UnboundedReceiver<BackendEvent>) {
    let (ev_tx, events) = unbounded_channel();
    // Nobody answers: what is tested here asks nothing
    let (_, answers) = std::sync::mpsc::channel();
    let quitting = Arc::new(AtomicBool::new(false));
    (ChannelAuthenticator::new(ev_tx, answers, quitting), events)
}

fn states(events: &mut UnboundedReceiver<BackendEvent>) -> Vec<ConnectionState> {
    std::iter::from_fn(|| events.try_recv().ok())
        .filter_map(|event| match event {
            BackendEvent::ConnectionState(state) => Some(state),
            BackendEvent::AuthDetails(_) => None,
            other => panic!("{other:?} isn't about the connection"),
        })
        .collect()
}

#[test]
fn a_missing_network_is_waited_for_and_no_error() {
    let (mut auth, mut events) = authenticator();
    assert!(auth.unreachable("Network is unreachable (os error 101)"));
    assert!(auth.unreachable("Network is unreachable (os error 101)"));
    assert_eq!(states(&mut events), [ConnectionState::WaitingForNetwork]);
}

#[test]
fn the_connection_is_there_once_telegram_answers() {
    let (mut auth, mut events) = authenticator();
    auth.told(LoginDetails::default());
    auth.told(LoginDetails::default());
    assert_eq!(states(&mut events), [ConnectionState::Connected]);
}

#[test]
fn signing_in_is_needed_before_telegram_answers() {
    let (mut auth, mut events) = authenticator();
    let details = LoginDetails {
        leaves_qr: true,
        ..Default::default()
    };
    auth.sign_in_needed(details.clone());
    assert_eq!(events.try_recv(), Ok(BackendEvent::SignInNeeded(details)));
    assert!(events.try_recv().is_err(), "nothing about the connection");
}

#[test]
fn quitting_ends_the_wait_for_a_network() {
    let (mut auth, _events) = authenticator();
    auth.quitting.store(true, Ordering::Relaxed);
    assert!(!auth.can_answer());
    assert!(!auth.unreachable("timed out"));
}
