use std::sync::atomic::AtomicUsize;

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

/// Somebody who signs in with a number, and does nothing but sign out.
struct Fake {
    /// How many of them were closed.
    closed: Arc<AtomicUsize>,
}

impl Account for Fake {
    async fn sign_in(&mut self, auth: &mut ChannelAuthenticator) -> Result<(), ConnectError> {
        match auth.login() {
            Login::PhoneNumber(_) => Ok(()),
            Login::QrCode => Err(ConnectError::NotAuthorized),
        }
    }

    async fn serve(&mut self, ends: &mut Ends) -> Ended {
        loop {
            tokio::select! {
                _ = &mut ends.quit => return Ended::Stopped,
                command = ends.commands.recv() => match command {
                    Some(BackendCommand::LogOut) => return Ended::SignedOut,
                    Some(_) => {}
                    None => return Ended::Stopped,
                }
            }
        }
    }

    async fn close(self, _auth: &mut ChannelAuthenticator) {
        self.closed.fetch_add(1, Ordering::Relaxed);
    }
}

/// What is asked for next.
async fn prompt(events: &mut UnboundedReceiver<BackendEvent>) -> AuthPrompt {
    loop {
        match events.recv().await.expect("the backend is there") {
            BackendEvent::AuthPrompt(prompt) => return prompt,
            BackendEvent::ConnectionState(_) => {}
            other => panic!("{other:?} isn't about signing in"),
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn whoever_signs_out_is_asked_to_sign_in_again() {
    let (commands, cmd_rx) = unbounded_channel();
    let (ev_tx, mut events) = unbounded_channel();
    let (quit, quit_rx) = oneshot::channel();
    let ends = Ends {
        commands: cmd_rx,
        events: ev_tx,
        quit: quit_rx,
        files: OwnFiles {
            config: "config.toml".into(),
            theme: "theme.toml".into(),
        },
    };
    let closed = Arc::new(AtomicUsize::new(0));
    let fakes = Arc::clone(&closed);
    let open = async move || {
        let closed = Arc::clone(&fakes);
        Ok(Fake { closed })
    };
    let running = tokio::spawn(run_accounts(open, ends));

    for signed_out in 0..2 {
        assert_eq!(prompt(&mut events).await, AuthPrompt::Login);
        // Links are for everybody, and chats only for whoever is signed in
        commands.send(BackendCommand::OpenChat(1)).unwrap();
        let link = BackendCommand::OpenUrl("javascript:1".to_owned());
        commands.send(link).unwrap();
        assert!(matches!(
            events.recv().await,
            Some(BackendEvent::Status(_, false))
        ));
        assert_eq!(closed.load(Ordering::Relaxed), signed_out);
        let number = AuthAnswer::Phone("+15551234567".to_owned());
        commands.send(BackendCommand::Auth(number)).unwrap();
        assert_eq!(prompt(&mut events).await, AuthPrompt::Ready);
        commands.send(BackendCommand::LogOut).unwrap();
    }

    assert_eq!(prompt(&mut events).await, AuthPrompt::Login);
    quit.send(()).unwrap();
    running.await.unwrap();
    assert_eq!(closed.load(Ordering::Relaxed), 3);
}
