//! The whole app over the offline demo backend, for tests: the mouse and the keys go
//! through Rune, which draws without a window, and what is shown is read back from its
//! elements. Nothing waits: the backend is polled by hand until it has nothing left to do,
//! so a test always sees the same thing.

use std::{
    ffi::OsString,
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::{
        Arc, Mutex,
        mpsc::{Sender, channel},
    },
    task::{Context, Waker},
    time::{Duration, Instant},
};

use rune::{Env, ImageCache, Key, KeyEvent, Mods, Runtime};
use tgrs_app::{
    bridge::{BackendCommand, BackendEvent, run_demo_backend},
    session::Clock,
    settings::{SharedCliOverrides, SharedSettings},
    theme::watch::{Change, Watch},
};
use tgrs_client::store::Store;
use tgrs_core::model::MessageEntry;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use super::TelegramApp;

/// Seconds between two frames.
const FRAME: f64 = 1.0 / 60.0;
/// Seconds after which nothing moves any more.
const MOMENT: f64 = 1.0;

/// The window's size.
const SIZE: Place = (1100.0, 800.0);

/// A place in the window.
pub(crate) type Place = (f32, f32);

/// How far from its place something is, and whether it leaves; `None` if it isn't there.
pub(crate) type Way = Option<(Place, bool)>;

/// A clock that stands still unless it is told that time passes.
struct ManualClock {
    started: Instant,
    passed: Mutex<Duration>,
}

impl Clock for ManualClock {
    fn now_unix(&self) -> i64 {
        1_797_314_400 + self.passed.lock().unwrap().as_secs() as i64
    }

    fn now_instant(&self) -> Instant {
        self.started + *self.passed.lock().unwrap()
    }
}

/// The app as it runs, over the demo's chats: Alice, a forum about Rust, a group about design
/// and an archived channel.
pub(crate) struct DemoApp {
    pub(crate) runtime: Runtime<TelegramApp>,
    asked: UnboundedReceiver<BackendCommand>,
    to_backend: UnboundedSender<BackendCommand>,
    answers: UnboundedReceiver<BackendEvent>,
    to_app: UnboundedSender<BackendEvent>,
    themes: Sender<Change>,
    clock: Arc<ManualClock>,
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
        crate::design::install(&settings.theme, None);
        let store = Arc::new(Store::default());
        let (commands, asked) = unbounded_channel();
        let (to_app, received) = unbounded_channel();
        let clock = Arc::new(ManualClock {
            started: Instant::now(),
            passed: Mutex::default(),
        });
        let mut app = TelegramApp::new(
            settings,
            Arc::clone(&store),
            commands,
            received,
            None,
            Arc::clone(&clock) as Arc<dyn Clock>,
        );
        let (theme_changed, themes) = channel();
        app.themes = themes;
        let (to_backend, commands_rx) = unbounded_channel();
        let (events, answers) = unbounded_channel();
        let env = Env::new(true, 1.0);
        let mut app = Self {
            runtime: crate::window(app, &[], None).headless_runtime(SIZE, env),
            asked,
            to_backend,
            answers,
            to_app,
            themes: theme_changed,
            clock,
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

    /// The app with this `theme`, and `messages` at the end of the open chat.
    pub(crate) fn showing(theme: &str, messages: Vec<MessageEntry>) -> Self {
        let mut app = Self::new();
        let store = &app.runtime.state.session.store;
        store.open_chat_messages().insert_messages(messages);
        app.backend_says(BackendEvent::StoreUpdated {
            sidebar: false,
            timeline: true,
        });
        app.theme_is(theme);
        app
    }

    /// Draws until nothing changes any more, with everything asked for done.
    pub(crate) fn settle(&mut self) {
        loop {
            // What a handler asks of the layout is answered a frame later
            for _ in 0..3 {
                self.runtime.frame(MOMENT);
            }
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

    /// Lets `time` pass, in which nobody does anything.
    pub(crate) fn wait(&mut self, time: Duration) {
        self.time_flies(time);
        self.runtime.frame(time.as_secs_f64());
        self.settle();
    }

    /// Lets `time` pass without a look at the window.
    pub(crate) fn time_flies(&mut self, time: Duration) {
        *self.clock.passed.lock().unwrap() += time;
    }

    /// The backend says `event`.
    pub(crate) fn backend_says(&mut self, event: BackendEvent) {
        self.to_app.send(event).unwrap();
        self.settle();
    }

    /// The backend says `event`, and a moment later the window is as this gives it: how far
    /// what says or is keyed each of `names` is from its place, if it is there, and whether it
    /// leaves.
    pub(crate) fn meanwhile<const N: usize>(
        &mut self,
        event: BackendEvent,
        names: [&str; N],
    ) -> [Way; N] {
        self.to_app.send(event).unwrap();
        self.a_moment_later(names)
    }

    /// As [`Self::meanwhile`] after a click on what says `text`.
    #[track_caller]
    pub(crate) fn click_meanwhile<const N: usize>(
        &mut self,
        text: &str,
        names: [&str; N],
    ) -> [Way; N] {
        let at = self.place(text);
        self.move_pressed(at, at);
        self.a_moment_later(names)
    }

    /// As [`Self::meanwhile`] after the wheel turned there.
    pub(crate) fn wheel_meanwhile<const N: usize>(
        &mut self,
        (x, y): Place,
        by: f32,
        names: [&str; N],
    ) -> [Way; N] {
        self.runtime.pointer_move(x, y);
        self.runtime.wheel(x, y, by);
        self.a_moment_later(names)
    }

    fn a_moment_later<const N: usize>(&mut self, names: [&str; N]) -> [Way; N] {
        for _ in 0..4 {
            self.runtime.frame(FRAME);
        }
        let elements = self.runtime.elements();
        let ways = names.map(|name| {
            let is = |words: &Option<String>| words.as_deref() == Some(name);
            let named = elements.iter().find(|e| is(&e.text) || is(&e.key));
            named.map(|element| {
                let [x, y, ..] = element.rect;
                let [to_x, to_y, ..] = element.target;
                ((x - to_x, y - to_y), element.exiting)
            })
        });
        self.settle();
        ways
    }

    /// Pictures have their places from now on.
    pub(crate) fn has_pictures(&mut self) {
        self.runtime.state.images = Some(ImageCache::new(Arc::new(|| {})));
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

    /// Where the last thing on the screen is that says `text`, alone or in more: a chat's
    /// row comes before its header.
    fn find(&self, text: &str) -> Option<[f32; 4]> {
        let elements = self.runtime.elements().into_iter().rev();
        let mut said = elements.filter(|element| {
            let says = |words: &Option<String>| words.as_ref().is_some_and(|w| w.contains(text));
            let [_, y, _, height] = element.rect;
            // Rows just out of view are built as well
            let in_view = !element.exiting && y + height > 0.0 && y < SIZE.1;
            in_view && (says(&element.text) || says(&element.accessible_name))
        });
        said.next().map(|element| element.rect)
    }

    #[track_caller]
    pub(crate) fn shows(&self, texts: &[&str]) {
        for text in texts {
            assert!(self.find(text).is_some(), "{text:?} isn't shown");
        }
    }

    #[track_caller]
    pub(crate) fn hides(&self, text: &str) {
        assert!(self.find(text).is_none(), "{text:?} is shown");
    }

    /// The left, the top, the width and the height of what says `text`.
    #[track_caller]
    pub(crate) fn rect(&self, text: &str) -> [f32; 4] {
        let found = self.find(text);
        found.unwrap_or_else(|| panic!("{text:?} isn't shown"))
    }

    /// The left, the top, the width and the height of the element keyed `key`.
    #[track_caller]
    pub(crate) fn rect_of(&self, key: &str) -> [f32; 4] {
        let mut elements = self.runtime.elements().into_iter();
        let found = elements.find(|element| element.key.as_deref() == Some(key));
        found.unwrap_or_else(|| panic!("no {key:?}")).rect
    }

    /// Where `text` is.
    #[track_caller]
    pub(crate) fn place(&self, text: &str) -> Place {
        let [x, y, w, h] = self.rect(text);
        (x + w / 2.0, y + h / 2.0)
    }

    /// Clicks on what says `text`.
    #[track_caller]
    pub(crate) fn click(&mut self, text: &str) {
        self.click_at(self.place(text));
    }

    /// Clicks there.
    pub(crate) fn click_at(&mut self, at: Place) {
        self.drag(at, at);
    }

    /// Opens the menu of what says `text`.
    #[track_caller]
    pub(crate) fn right_click(&mut self, text: &str) {
        self.right_click_at(self.place(text));
    }

    /// Opens the menu of what is there.
    pub(crate) fn right_click_at(&mut self, (x, y): Place) {
        self.runtime.pointer_move(x, y);
        self.runtime.secondary_down(x, y);
        self.runtime.secondary_up(x, y);
        self.settle();
    }

    /// Moves the pointer there.
    pub(crate) fn point_at(&mut self, at: Place) {
        self.runtime.pointer_move(at.0, at.1);
        self.settle();
    }

    /// Turns the mouse wheel there, up when `by` is above zero.
    pub(crate) fn wheel(&mut self, at: Place, by: f32) {
        self.runtime.pointer_move(at.0, at.1);
        self.runtime.wheel(at.0, at.1, by);
        self.settle();
    }

    /// Drags the mouse from one place to another.
    pub(crate) fn drag(&mut self, from: Place, to: Place) {
        self.move_pressed(from, to);
        self.settle();
    }

    fn move_pressed(&mut self, from: Place, to: Place) {
        self.runtime.pointer_move(from.0, from.1);
        self.runtime.frame(FRAME);
        self.runtime.pointer_down(from.0, from.1);
        self.runtime.frame(FRAME);
        if from != to {
            self.runtime.pointer_move(to.0, to.1);
            self.runtime.frame(FRAME);
        }
        self.runtime.pointer_up(to.0, to.1);
    }

    /// Presses `keys` one after the other, such as `ctrl+f Escape`.
    pub(crate) fn press(&mut self, keys: &str) {
        for chord in keys.split_whitespace() {
            let (modifiers, name) = chord.rsplit_once('+').unwrap_or(("", chord));
            let has = |modifier| modifiers.split('+').any(|m| m == modifier);
            let mods = Mods {
                shift: has("shift"),
                cmd: has("ctrl"),
                alt: has("alt"),
                ctrl: has("ctrl"),
                logo: false,
            };
            let key = match name {
                "Enter" => Key::Enter,
                "Escape" => Key::Escape,
                "Backspace" => Key::Backspace,
                "Up" => Key::Up,
                "Down" => Key::Down,
                "Left" => Key::Left,
                "End" => Key::End,
                _ if mods.ctrl => Key::Command(name.parse().unwrap()),
                _ => Key::Text(name.to_owned()),
            };
            self.runtime.key(KeyEvent { key, mods });
            self.settle();
        }
    }

    /// Types `text` where the focus is.
    pub(crate) fn type_text(&mut self, text: &str) {
        for letter in text.chars() {
            self.runtime.key(KeyEvent {
                key: Key::Text(letter.into()),
                mods: Mods::NONE,
            });
        }
        self.settle();
    }

    /// Drops files on the middle of the window.
    pub(crate) fn drop_files(&mut self, files: &[&str]) {
        let files = files.iter().map(PathBuf::from).collect();
        self.runtime.drop_files(files, Some((700.0, 400.0)));
        self.settle();
    }
}
