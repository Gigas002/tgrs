//! The whole app over the offline demo backend, for tests: the mouse and the keys go
//! through egui, and what is shown is read back from the tree it makes for screen readers.
//! Nothing waits: the backend is polled by hand until it has nothing left to do, so a test
//! always sees the same thing.

use std::{
    ffi::OsString,
    future::Future,
    pin::Pin,
    sync::{Arc, mpsc::Sender},
    task::{Context, Waker},
};

use egui::{Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect};
use egui_kittest::{Harness, Node, kittest::Queryable};
use tgrs_app::{
    bridge::{BackendCommand, BackendEvent, run_demo_backend},
    settings::{SharedCliOverrides, SharedSettings},
    theme::watch::{Change, Watch},
};
use tgrs_client::store::Store;
use tgrs_egui_ui::tokens::{Fonts, install_fonts};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::TelegramApp;

/// The app as it runs, over the demo's chats: Alice, a forum about Rust, a group about design
/// and an archived channel.
pub(crate) struct DemoApp {
    pub(crate) harness: Harness<'static, TelegramApp>,
    asked: UnboundedReceiver<BackendCommand>,
    to_backend: UnboundedSender<BackendCommand>,
    answers: UnboundedReceiver<BackendEvent>,
    to_app: Sender<BackendEvent>,
    themes: Sender<Change>,
    backend: Pin<Box<dyn Future<Output = ()>>>,
    sent: Vec<BackendCommand>,
}

impl DemoApp {
    /// The app just after it started.
    pub(crate) fn new() -> Self {
        let dir = if cfg!(windows) {
            "C:/nonexistent"
        } else {
            "/nonexistent"
        };
        let home = |name: &str| (name == "HOME").then(|| OsString::from(dir));
        let settings = SharedSettings::resolve(SharedCliOverrides::default(), &home).unwrap();
        let store = Arc::new(Store::default());
        let (commands, asked) = unbounded_channel();
        let (to_app, received) = std::sync::mpsc::channel();
        let (themes, changes) = std::sync::mpsc::channel();
        let theme = settings.theme.clone();
        let app = TelegramApp::new(settings, Arc::clone(&store), commands, received, changes);
        let (to_backend, commands_rx) = unbounded_channel();
        let (events, answers) = unbounded_channel();
        let harness = Harness::builder()
            .with_size([1100.0, 800.0])
            .allow_missing_glyphs()
            .with_context_setup(move |ctx| {
                install_fonts(ctx, Fonts::default());
                crate::design::install(ctx, &theme);
            })
            .build_ui_state(
                |ui, app: &mut TelegramApp| {
                    app.listen(ui.ctx());
                    app.show(ui);
                },
                app,
            );
        let mut app = Self {
            harness,
            asked,
            to_backend,
            answers,
            to_app,
            themes,
            backend: Box::pin(run_demo_backend(store, commands_rx, events)),
            sent: Vec::new(),
        };
        app.settle();
        app.sent.clear();
        app
    }

    /// The app with the chat called `title` open.
    pub(crate) fn in_chat(title: &str) -> Self {
        let mut app = Self::new();
        app.click(title);
        app.sent.clear();
        app
    }

    /// Draws until nothing changes any more, with everything asked for done.
    pub(crate) fn settle(&mut self) {
        loop {
            self.harness.run();
            while let Ok(command) = self.asked.try_recv() {
                // The demo would copy it for real
                if !matches!(command, BackendCommand::CopyText(_)) {
                    self.to_backend.send(command.clone()).unwrap();
                }
                self.sent.push(command);
            }
            let waker = &mut Context::from_waker(Waker::noop());
            assert!(self.backend.as_mut().poll(waker).is_pending());
            let mut quiet = true;
            while let Ok(event) = self.answers.try_recv() {
                self.to_app.send(event).unwrap();
                quiet = false;
            }
            if quiet {
                return;
            }
        }
    }

    /// The backend says `event`.
    pub(crate) fn backend_says(&mut self, event: BackendEvent) {
        self.to_app.send(event).unwrap();
        self.settle();
    }

    /// `theme.toml` holds `file` now.
    pub(crate) fn theme_is(&mut self, file: &str) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("theme.toml");
        let mut watch = Watch::new(path.clone(), dir.path().to_owned());
        std::fs::write(path, file).unwrap();
        let change = watch.look().expect("the file is new");
        self.themes.send(change).unwrap();
        self.settle();
    }

    /// What was asked of the backend since the last time.
    pub(crate) fn sent(&mut self) -> Vec<BackendCommand> {
        std::mem::take(&mut self.sent)
    }

    /// Whether something on the screen says `text`, alone or in more.
    pub(crate) fn is_shown(&self, text: &str) -> bool {
        self.find(text).is_some()
    }

    /// The last thing on the screen that says `text`: a chat's row comes before its header.
    fn find<'a>(&'a self, text: &'a str) -> Option<Node<'a>> {
        let nodes = self.harness.query_all_by(move |node| {
            let says = |words: Option<String>| words.is_some_and(|words| words.contains(text));
            says(node.label()) || says(node.value()) || says(node.placeholder().map(str::to_owned))
        });
        nodes.last()
    }

    #[track_caller]
    pub(crate) fn shows(&self, texts: &[&str]) {
        for text in texts {
            assert!(self.is_shown(text), "{text:?} isn't shown");
        }
    }

    #[track_caller]
    pub(crate) fn hides(&self, text: &str) {
        assert!(!self.is_shown(text), "{text:?} is shown");
    }

    /// The area of what says `text`.
    #[track_caller]
    pub(crate) fn rect(&self, text: &str) -> Rect {
        let node = self.find(text);
        let node = node.unwrap_or_else(|| panic!("{text:?} isn't shown"));
        node.rect()
    }

    /// Where `text` is.
    #[track_caller]
    pub(crate) fn place(&self, text: &str) -> Pos2 {
        self.rect(text).center()
    }

    /// Clicks on what says `text`.
    #[track_caller]
    pub(crate) fn click(&mut self, text: &str) {
        self.press_mouse(self.place(text), PointerButton::Primary, Modifiers::NONE);
    }

    /// Opens the menu of what says `text`.
    #[track_caller]
    pub(crate) fn right_click(&mut self, text: &str) {
        self.press_mouse(self.place(text), PointerButton::Secondary, Modifiers::NONE);
    }

    /// Presses a mouse button at `pos` and lets it go.
    pub(crate) fn press_mouse(&mut self, pos: Pos2, button: PointerButton, modifiers: Modifiers) {
        self.harness.hover_at(pos);
        for pressed in [true, false] {
            let press = Event::PointerButton {
                pos,
                button,
                pressed,
                modifiers,
            };
            self.harness.event_modifiers(press, modifiers);
        }
        self.settle();
        // The next click isn't a double one
        self.harness.input_mut().time = Some(self.harness.ctx.time() + 5.0);
        self.settle();
    }

    /// Drags the mouse from one place to another.
    pub(crate) fn drag(&mut self, from: Pos2, to: Pos2) {
        self.harness.hover_at(from);
        self.harness.drag_at(from);
        self.harness.hover_at(to);
        self.harness.drop_at(to);
        self.settle();
    }

    /// Presses `keys` one after the other, such as `ctrl+f Escape`.
    pub(crate) fn press(&mut self, keys: &str) {
        for chord in keys.split_whitespace() {
            let (modifiers, name) = chord.rsplit_once('+').unwrap_or(("", chord));
            let has = |modifier| modifiers.split('+').any(|m| m == modifier);
            let modifiers = Modifiers {
                alt: has("alt"),
                ctrl: has("ctrl"),
                shift: has("shift"),
                command: has("ctrl"),
                ..Modifiers::NONE
            };
            let key = Key::from_name(name).unwrap_or_else(|| panic!("no key {name}"));
            let events = [true, false].map(|pressed| Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            });
            let mut input = RawInput {
                events: events.into(),
                ..RawInput::default()
            };
            let ctx = self.harness.ctx.clone();
            self.harness.state_mut().take_keys(&ctx, &mut input);
            for event in input.events {
                self.harness.event_modifiers(event, modifiers);
            }
            self.settle();
        }
    }

    /// Types `text` where the focus is.
    pub(crate) fn type_text(&mut self, text: &str) {
        self.harness.event(Event::Text(text.to_owned()));
        self.settle();
    }
}
