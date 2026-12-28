//! The whole app over the offline demo backend, for tests: keys go through the run loop's own
//! functions and the screen is read back as text. Nothing waits: the backend is polled by
//! hand until it has nothing left to do, so a test always sees the same thing.

use std::{
    future::Future,
    pin::{Pin, pin},
    sync::Arc,
    task::{Context, Poll, Waker},
};

use ratatui::{Terminal, backend::TestBackend};
use tgrs_app::{
    bridge::{BackendCommand, BackendEvent, run_demo_backend},
    session::Action as SessionAction,
    theme::watch::Watch,
};
use tgrs_client::store::Store;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};
use unicode_width::UnicodeWidthStr;

use super::{action::Action, backend, context::AppContext, event::Event};
use crate::{
    settings::{Settings, look::Restyled},
    ui::{Tui, clock::ManualClock, component_name::ComponentName, events::tests::ScriptedEvents},
};

/// The width and height of the screen.
const SCREEN: (u16, u16) = (110, 30);

/// The app as it runs, over the demo's chats: Alice, a forum about Rust, a group about design
/// and an archived channel.
pub(crate) struct DemoApp {
    pub(crate) context: Arc<AppContext>,
    pub(crate) tui: Tui,
    clock: Arc<ManualClock>,
    commands: UnboundedSender<BackendCommand>,
    asked: UnboundedReceiver<BackendCommand>,
    to_backend: UnboundedSender<BackendCommand>,
    answers: UnboundedReceiver<BackendEvent>,
    backend: Pin<Box<dyn Future<Output = ()>>>,
    sent: Vec<BackendCommand>,
    /// What the external editor was opened with.
    pub(crate) edited: Vec<String>,
}

/// The result of `future`, which must not wait for anything.
fn ready<F: Future>(future: F) -> F::Output {
    match pin!(future).poll(&mut Context::from_waker(Waker::noop())) {
        Poll::Ready(output) => output,
        Poll::Pending => panic!("a test would wait"),
    }
}

impl DemoApp {
    /// The app just after it started: the chat list has the focus.
    pub(crate) fn new() -> Self {
        Self::with_settings(&Settings::for_tests())
    }

    /// The app with `settings`.
    pub(crate) fn with_settings(settings: &Settings) -> Self {
        let clock = Arc::new(ManualClock::default());
        let store = Arc::new(Store::default());
        let shared: Arc<ManualClock> = Arc::clone(&clock);
        let context = Arc::new(AppContext::with_clock(settings, Arc::clone(&store), shared));
        let mut tui = Tui::new(Arc::clone(&context));
        tui.register_action_handler(context.action_tx().clone())
            .unwrap();
        let (commands, asked) = unbounded_channel();
        let (to_backend, commands_rx) = unbounded_channel();
        let (events, answers) = unbounded_channel();
        let mut app = Self {
            context,
            tui,
            clock,
            commands,
            asked,
            to_backend,
            answers,
            backend: Box::pin(run_demo_backend(store, commands_rx, events)),
            sent: Vec::new(),
            edited: Vec::new(),
        };
        app.settle();
        app.sent.clear();
        app
    }

    /// The app with the chat called `title` open and its messages focused.
    pub(crate) fn in_chat(title: &str) -> Self {
        let mut app = Self::new();
        app.open(title);
        app
    }

    /// Opens the chat called `title` and focuses its messages.
    pub(crate) fn open(&mut self, title: &str) {
        let chat = self.context.store().chat_list();
        let chat = chat.iter().find(|chat| chat.chat_name.contains(title));
        let chat_id = chat.unwrap_or_else(|| panic!("no chat {title}")).chat_id;
        self.act(SessionAction::OpenChat(chat_id));
        self.send(Action::FocusComponent(ComponentName::Chat));
        self.sent.clear();
    }

    /// Lets everything asked for happen.
    pub(crate) fn settle(&mut self) {
        loop {
            let update = &mut |action| self.tui.update(action);
            backend::apply_effects(&self.context, &self.commands, update).unwrap();
            let action = self.context.action_rx().try_recv();
            match action {
                Ok(Action::OpenEditor(text)) => self.edited.push(text),
                Ok(action) => {
                    super::perform(&self.context, &mut self.tui, &self.commands, action).unwrap();
                }
                Err(_) => {
                    while let Ok(command) = self.asked.try_recv() {
                        // The demo would copy it for real
                        if !matches!(command, BackendCommand::CopyText(_)) {
                            self.to_backend.send(command.clone()).unwrap();
                        }
                        self.sent.push(command);
                    }
                    let waker = &mut Context::from_waker(Waker::noop());
                    assert!(self.backend.as_mut().poll(waker).is_pending());
                    let events: Vec<_> =
                        std::iter::from_fn(|| self.answers.try_recv().ok()).collect();
                    if events.is_empty() {
                        return;
                    }
                    for event in backend::fold_updates(events) {
                        backend::handle_event(&self.context, event);
                    }
                }
            }
        }
    }

    /// The backend says `event`.
    pub(crate) fn backend_says(&mut self, event: BackendEvent) {
        backend::handle_event(&self.context, event);
        self.settle();
    }

    /// Something in the session.
    pub(crate) fn act(&mut self, action: SessionAction) {
        self.send(Action::Session(action));
    }

    /// `theme.toml` is saved with `toml` in it.
    pub(crate) fn save_theme(&mut self, toml: &str) {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("theme.toml");
        let mut watch = Watch::new(file.clone(), dir.path().to_owned());
        std::fs::write(&file, toml).unwrap();
        let change = watch.look().expect("the file is new");
        self.send(Action::Restyle(Box::new(Restyled::new(change, &file))));
    }

    /// An action, as if a key was bound to it.
    pub(crate) fn send(&mut self, action: Action) {
        self.context.action_tx().send(action).unwrap();
        self.settle();
    }

    /// The terminal reports `event`.
    pub(crate) fn event(&mut self, event: Event) {
        let mut rest = ScriptedEvents::new(Arc::clone(&self.clock), []);
        ready(super::handle_tui_backend_one_event(
            Arc::clone(&self.context),
            &mut self.tui,
            &mut rest,
            event,
        ))
        .unwrap();
        self.settle();
    }

    /// Presses `keys` one after the other, named as in keymap.toml: `down enter alt+1`.
    pub(crate) fn press(&mut self, keys: &str) {
        for key in keys.split_whitespace() {
            let event = key.parse().unwrap_or_else(|e| panic!("{key}: {e:?}"));
            self.event(event);
        }
    }

    /// Types `text`, a key for each character.
    pub(crate) fn type_text(&mut self, text: &str) {
        for c in text.chars() {
            self.event(Event::Key(
                crossterm::event::KeyCode::Char(c),
                crossterm::event::KeyModifiers::NONE,
            ));
        }
    }

    /// What was asked of the backend since the last time.
    pub(crate) fn sent(&mut self) -> Vec<BackendCommand> {
        std::mem::take(&mut self.sent)
    }

    /// The pane or popup with the focus.
    pub(crate) fn focused(&self) -> Option<ComponentName> {
        self.context.focused_component()
    }

    /// The screen, a line for each row without the spaces at its end.
    pub(crate) fn screen(&mut self) -> String {
        let (width, height) = SCREEN;
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal
            .draw(|frame| self.tui.draw(frame, frame.area()).unwrap())
            .unwrap();
        let buffer = terminal.backend().buffer();
        let mut text = String::new();
        for y in 0..height {
            let mut x = 0;
            let mut line = String::new();
            while x < width {
                let symbol = buffer[(x, y)].symbol();
                line.push_str(symbol);
                x += symbol.width().max(1) as u16;
            }
            text.push_str(line.trim_end());
            text.push('\n');
        }
        text
    }

    /// Asserts that every one of `texts` is on the screen.
    #[track_caller]
    pub(crate) fn shows(&mut self, texts: &[&str]) {
        let screen = self.screen();
        for text in texts {
            assert!(screen.contains(text), "{text:?} isn't shown:\n{screen}");
        }
    }

    /// Asserts that `text` isn't on the screen.
    #[track_caller]
    pub(crate) fn hides(&mut self, text: &str) {
        let screen = self.screen();
        assert!(!screen.contains(text), "{text:?} is shown:\n{screen}");
    }

    /// Clicks on `text`, which is on the screen.
    #[track_caller]
    pub(crate) fn click(&mut self, text: &str) {
        let screen = self.screen();
        let (row, column) = screen
            .lines()
            .enumerate()
            .find_map(|(row, line)| Some((row, line[..line.find(text)?].width())))
            .unwrap_or_else(|| panic!("{text:?} isn't shown:\n{screen}"));
        self.event(Event::Mouse(crossterm::event::MouseEvent {
            kind: crossterm::event::MouseEventKind::Down(crossterm::event::MouseButton::Left),
            column: column as u16,
            row: row as u16,
            modifiers: crossterm::event::KeyModifiers::NONE,
        }));
    }
}
