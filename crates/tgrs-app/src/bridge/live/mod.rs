//! The backend for frontends that run their own event loop: TDLib on a thread of its own,
//! talked to over channels.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

#[cfg(feature = "media-preview")]
use qrcode::Color as QrColor;
use qrcode::QrCode;
use tgrs_client::{
    Authenticator, ConnectionState, Detour, Login, LoginDetails, Unattended, store::Store,
};
use tokio::sync::{
    mpsc::{UnboundedReceiver, UnboundedSender},
    oneshot,
};

use super::{
    backend::{Backend, BackendConfig, Changed},
    connect::{ConnectError, Connection},
    types::{AuthAnswer, AuthPrompt, BackendCommand, BackendEvent},
};
use crate::settings::SharedSettings;

/// How long quitting waits for TDLib to close its database.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(5);
/// Store changes are told at most this often: TDLib sends them in bursts.
const FLUSH: Duration = Duration::from_millis(40);

/// The `logout` subcommand: signs out the session kept in the database.
pub fn run_logout(settings: &SharedSettings) -> Result<(), ConnectError> {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .expect("failed to build the Tokio runtime")
        .block_on(async {
            connection(settings, Arc::new(Store::default()))
                .await?
                .log_out(&mut Unattended)
                .await
        })
}

async fn connection(
    settings: &SharedSettings,
    store: Arc<Store>,
) -> Result<Connection, ConnectError> {
    Connection::open(
        settings.telegram.clone(),
        &settings.tdlib_log,
        settings.credentials,
        store,
    )
    .await
}

/// The backend's thread, to stop when the frontend quits.
#[derive(Debug)]
pub struct BackendThread {
    quit: oneshot::Sender<()>,
    stopped: std::sync::mpsc::Receiver<()>,
}

impl BackendThread {
    /// Closes TDLib and waits for it, a few seconds at most.
    pub fn stop(self) {
        let _ = self.quit.send(());
        if self.stopped.recv_timeout(CLOSE_TIMEOUT)
            == Err(std::sync::mpsc::RecvTimeoutError::Timeout)
        {
            tracing::warn!("TDLib didn't close in time");
        }
    }
}

/// The ends of the backend's channels, and its thread.
#[derive(Debug)]
pub struct RunningBackend {
    /// What to do.
    pub commands: UnboundedSender<BackendCommand>,
    /// What happened.
    pub events: UnboundedReceiver<BackendEvent>,
    /// Stops it.
    pub thread: BackendThread,
}

/// Starts the backend on a thread of its own: TDLib, or the offline demo.
pub fn spawn_backend(settings: SharedSettings, store: Arc<Store>, demo: bool) -> RunningBackend {
    let (commands, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (ev_tx, events) = tokio::sync::mpsc::unbounded_channel();
    let (quit, quit_rx) = oneshot::channel();
    let (stopped_tx, stopped) = std::sync::mpsc::channel();

    std::thread::Builder::new()
        .name("tgrs-backend".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .expect("failed to build the Tokio runtime");
            runtime.block_on(async move {
                if demo {
                    tokio::select! {
                        () = super::demo::run_demo_backend(store, cmd_rx, ev_tx) => {}
                        _ = quit_rx => {}
                    }
                } else {
                    run_live_backend(settings, store, cmd_rx, ev_tx, quit_rx).await;
                }
            });
            // A download may still be waiting for the network
            runtime.shutdown_background();
            let _ = stopped_tx.send(());
        })
        .expect("failed to spawn the backend thread");

    RunningBackend {
        commands,
        events,
        thread: BackendThread { quit, stopped },
    }
}

/// Asks the frontend, and waits for its answers.
struct ChannelAuthenticator {
    ev_tx: UnboundedSender<BackendEvent>,
    answers: std::sync::mpsc::Receiver<AuthAnswer>,
    /// The frontend is gone.
    closed: bool,
    /// What came instead of an answer.
    detour: Option<Detour>,
    /// A QR code is shown, and nothing is asked.
    shows_qr: bool,
    /// The program ends: nobody waits for anything any more.
    quitting: Arc<AtomicBool>,
    /// What the frontend knows of the connection.
    connection: ConnectionState,
}

/// What `answer` is while something else than how to log in is asked.
fn detour(answer: AuthAnswer) -> Result<Detour, AuthAnswer> {
    match answer {
        AuthAnswer::Phone(phone) => Ok(Detour::Login(Login::PhoneNumber(phone))),
        AuthAnswer::QrCode => Ok(Detour::Login(Login::QrCode)),
        AuthAnswer::ResendCode => Ok(Detour::ResendCode),
        answer @ (AuthAnswer::Text(_) | AuthAnswer::Registration(..)) => Err(answer),
    }
}

impl ChannelAuthenticator {
    fn new(
        ev_tx: UnboundedSender<BackendEvent>,
        answers: std::sync::mpsc::Receiver<AuthAnswer>,
        quitting: Arc<AtomicBool>,
    ) -> Self {
        Self {
            ev_tx,
            answers,
            closed: false,
            detour: None,
            shows_qr: false,
            quitting,
            connection: ConnectionState::Connecting,
        }
    }

    /// Tells the frontend that the connection is in this `state` now.
    fn connection_is(&mut self, state: ConnectionState) {
        if self.connection != state {
            self.connection = state;
            let _ = self.ev_tx.send(BackendEvent::ConnectionState(state));
        }
    }

    fn ask(&mut self, prompt: AuthPrompt) -> AuthAnswer {
        self.shows_qr = false;
        let _ = self.ev_tx.send(BackendEvent::AuthPrompt(prompt));
        tokio::task::block_in_place(|| self.answers.recv()).unwrap_or_else(|_| {
            self.closed = true;
            AuthAnswer::Text(String::new())
        })
    }

    /// The answer, unless it is a [`Detour`], which is kept.
    fn ask_or_turn(&mut self, prompt: AuthPrompt) -> Option<AuthAnswer> {
        match detour(self.ask(prompt)) {
            Ok(detour) => {
                self.detour = Some(detour);
                None
            }
            Err(answer) => Some(answer),
        }
    }

    fn ask_text(&mut self, prompt: AuthPrompt) -> String {
        match self.ask_or_turn(prompt) {
            Some(AuthAnswer::Text(text)) => text,
            _ => String::new(),
        }
    }
}

impl Authenticator for ChannelAuthenticator {
    fn can_answer(&self) -> bool {
        !self.closed && !self.quitting.load(Ordering::Relaxed)
    }

    fn login(&mut self) -> Login {
        loop {
            match self.ask(AuthPrompt::Login) {
                AuthAnswer::QrCode => return Login::QrCode,
                AuthAnswer::Phone(p) | AuthAnswer::Text(p) | AuthAnswer::Registration(p, _) => {
                    return Login::PhoneNumber(p);
                }
                // There is no code yet
                AuthAnswer::ResendCode => {}
            }
        }
    }

    fn code(&mut self) -> String {
        self.ask_text(AuthPrompt::Code)
    }

    fn email_address(&mut self) -> String {
        self.ask_text(AuthPrompt::EmailAddress)
    }

    fn email_code(&mut self) -> String {
        self.ask_text(AuthPrompt::EmailCode)
    }

    fn password(&mut self) -> String {
        self.ask_text(AuthPrompt::Password)
    }

    fn registration(&mut self) -> (String, String) {
        match self.ask_or_turn(AuthPrompt::Registration) {
            Some(AuthAnswer::Registration(first, last)) => (first, last),
            Some(AuthAnswer::Text(first)) => (first, String::new()),
            _ => (String::new(), String::new()),
        }
    }

    fn unreachable(&mut self, message: &str) -> bool {
        tracing::warn!("can't reach Telegram: {message}");
        self.connection_is(ConnectionState::WaitingForNetwork);
        self.can_answer()
    }

    fn told(&mut self, details: LoginDetails) {
        // Telegram answered
        self.connection_is(ConnectionState::Connected);
        let _ = self.ev_tx.send(BackendEvent::AuthDetails(details));
    }

    fn detour(&mut self) -> Option<Detour> {
        use std::sync::mpsc::TryRecvError;
        while self.detour.is_none() && self.shows_qr {
            match self.answers.try_recv() {
                // The QR code is what is shown already
                Ok(AuthAnswer::QrCode) => {}
                Ok(answer) => self.detour = detour(answer).ok(),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    self.closed = true;
                    break;
                }
            }
        }
        self.detour.take()
    }

    fn confirm_link(&mut self, link: &str) {
        self.shows_qr = true;
        let qr_png = QrCode::new(link.as_bytes())
            .map(|code| render_qr_png(&code))
            .unwrap_or_default();
        let _ = self
            .ev_tx
            .send(BackendEvent::AuthPrompt(AuthPrompt::QrCode {
                link: link.to_owned(),
                qr_png,
            }));
    }

    fn report_error(&mut self, message: &str) {
        if !self.closed {
            let _ = self.ev_tx.send(BackendEvent::AuthError(message.to_owned()));
        }
    }
}

/// Renders a crisp high-DPI PNG of `code` (4-module white quiet zone, `#0E1621` modules).
pub(crate) fn render_qr_png(code: &QrCode) -> Vec<u8> {
    #[cfg(feature = "media-preview")]
    {
        let width = code.width();
        let quiet = 4usize;
        let scale = 8usize;
        let total = (width + quiet * 2) * scale;
        let mut img =
            image::RgbImage::from_pixel(total as u32, total as u32, image::Rgb([0xFF, 0xFF, 0xFF]));
        for (idx, color) in code.to_colors().into_iter().enumerate() {
            if color == QrColor::Dark {
                let mx = (idx % width) + quiet;
                let my = (idx / width) + quiet;
                for dy in 0..scale {
                    for dx in 0..scale {
                        img.put_pixel(
                            (mx * scale + dx) as u32,
                            (my * scale + dy) as u32,
                            image::Rgb([0x0E, 0x16, 0x21]),
                        );
                    }
                }
            }
        }
        let mut bytes = std::io::Cursor::new(Vec::new());
        if img.write_to(&mut bytes, image::ImageFormat::Png).is_ok() {
            return bytes.into_inner();
        }
    }
    let _ = code;
    Vec::new()
}

async fn run_live_backend(
    settings: SharedSettings,
    store: Arc<Store>,
    mut cmd_rx: UnboundedReceiver<BackendCommand>,
    ev_tx: UnboundedSender<BackendEvent>,
    mut quit: oneshot::Receiver<()>,
) {
    let _ = ev_tx.send(BackendEvent::ConnectionState(ConnectionState::Connecting));
    let mut connection = match connection(&settings, Arc::clone(&store)).await {
        Ok(connection) => connection,
        Err(e) => {
            let _ = ev_tx.send(BackendEvent::ConnectionState(ConnectionState::Connected));
            let _ = ev_tx.send(BackendEvent::Status(e.to_string(), true));
            return;
        }
    };
    let config = BackendConfig::from(&settings);

    // While signing in, only its answers get through
    let (answer_tx, answers) = std::sync::mpsc::channel::<AuthAnswer>();
    let quits = Arc::new(AtomicBool::new(false));
    let mut authenticator = ChannelAuthenticator::new(ev_tx.clone(), answers, Arc::clone(&quits));
    let (signed_in, mut sign_in_done) = oneshot::channel::<()>();
    let forward = tokio::spawn(async move {
        let quitting = loop {
            tokio::select! {
                _ = &mut sign_in_done => break false,
                _ = &mut quit => break true,
                command = cmd_rx.recv() => match command {
                    Some(BackendCommand::Auth(answer)) => {
                        let _ = answer_tx.send(answer);
                    }
                    Some(_) => {}
                    None => break true,
                }
            }
        };
        quits.store(quitting, Ordering::Relaxed);
        (cmd_rx, quit, quitting)
    });
    let result = connection.sign_in(&mut authenticator, &config).await;
    let _ = signed_in.send(());
    let Ok((cmd_rx, quit, quitting)) = forward.await else {
        return;
    };
    if let Err(e) = result {
        let _ = ev_tx.send(BackendEvent::Status(e.to_string(), true));
        connection.close(&mut authenticator).await;
        return;
    }
    if quitting {
        connection.close(&mut authenticator).await;
        return;
    }

    let _ = ev_tx.send(BackendEvent::ConnectionState(ConnectionState::Connected));
    let _ = ev_tx.send(BackendEvent::AuthPrompt(AuthPrompt::Ready));
    serve(&mut connection, store, config, cmd_rx, ev_tx, quit).await;
    connection.close(&mut authenticator).await;
}

/// Runs `commands` on the signed-in `connection` and tells what comes of them, and of
/// Telegram's updates, to `events`; until `quit`, or the client is signed out.
pub async fn serve(
    connection: &mut Connection,
    store: Arc<Store>,
    config: BackendConfig,
    mut commands: UnboundedReceiver<BackendCommand>,
    events: UnboundedSender<BackendEvent>,
    mut quit: oneshot::Receiver<()>,
) {
    let trims_cache = config.media.trims_cache();
    let backend = Backend::new(connection.client.requests(), store, config, events.clone());
    if trims_cache {
        backend.run(BackendCommand::TrimCache);
    }

    let mut flush = tokio::time::interval(FLUSH);
    flush.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut changed = Changed {
        sidebar: true,
        timeline: true,
    };
    loop {
        tokio::select! {
            _ = &mut quit => break,
            notification = connection.notifications.recv() => match notification {
                Some(notification) => {
                    let new = backend.notify(notification);
                    changed.sidebar |= new.sidebar;
                    changed.timeline |= new.timeline;
                }
                None => break,
            },
            command = commands.recv() => match command {
                Some(BackendCommand::LogOut) => {
                    connection.log_out_session().await;
                    let _ = events.send(BackendEvent::LoggedOut);
                    break;
                }
                Some(command) => backend.run(command),
                None => break,
            },
            _ = flush.tick(), if changed != Changed::default() => {
                let Changed { sidebar, timeline } = std::mem::take(&mut changed);
                let _ = events.send(BackendEvent::StoreUpdated { sidebar, timeline });
            }
        }
    }
}

#[cfg(test)]
mod tests;
