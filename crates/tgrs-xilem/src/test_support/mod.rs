//! The screens in a window that is only laid out, for tests: the mouse and the keys go through
//! Masonry, and what is shown is read back from its widgets. All text is in Masonry's own font
//! for tests, whichever the system has.

use std::{
    ffi::OsString,
    fmt::Debug,
    future::Future,
    path::PathBuf,
    pin::Pin,
    sync::{Arc, Mutex, mpsc::channel},
    task::{Context, Waker},
    time::{Duration, Instant},
};

use tgrs_app::{
    bridge::{AuthPrompt, BackendCommand, BackendEvent, demo::run_demo_backend},
    session::{Action, Clock, SystemClock},
    settings::{SharedCliOverrides, SharedSettings},
    theme::watch::Watch,
};
use tgrs_client::{model::MessageEntry, store::Store};
use tgrs_xilem_ui::{
    atoms::{
        line::LineWidget, message_text::MessageTextWidget, notice::NoticeWidget,
        push_button::PushButton, window_part::WindowPartWidget,
    },
    icons::DrawingWidget,
    tokens::{default_properties, font::DOTS_FILE},
};
use tokio::{
    runtime::Runtime,
    sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel},
};
use xilem::{
    AnyWidgetView, Blob, ViewCtx, WidgetView,
    core::{
        DynMessage, MessageCtx, MessageResult, ProxyError, RawProxy, SendMessage, View, ViewId,
        ViewPathTracker,
    },
    dpi::LogicalSize,
    masonry::{
        core::{
            CursorIcon, PointerButton, TextEvent, Widget, WidgetId, WidgetRef,
            keyboard::{Key, NamedKey},
        },
        kurbo::{Point, Rect, Vec2},
        testing::{TestHarness, TestHarnessParams},
        widgets::{Label, Passthrough, TextArea},
    },
};

use crate::{
    screens::app_logic,
    state::{AppState, KeyPress, Outgoing, XEvent},
};

/// A font whose signs are pictures: the first after the outline of an "a" is one that is half
/// red, the next is gray, and the last can't be read. `assets/pictures.py` makes it.
pub(crate) const PICTURES: &[u8] = include_bytes!("../../assets/pictures.ttf");

type Root = Box<AnyWidgetView<AppState>>;
type RootState = <Root as View<AppState, (), ViewCtx>>::ViewState;

/// The window's size.
const SIZE: (u32, u32) = (1280, 800);

/// Nothing of the tests runs beside them.
#[derive(Debug)]
struct NoProxy;

impl RawProxy for NoProxy {
    fn send_message(&self, _: Arc<[ViewId]>, message: SendMessage) -> Result<(), ProxyError> {
        Err(ProxyError::DriverFinished(message))
    }

    fn dyn_debug(&self) -> &dyn Debug {
        self
    }
}

/// A clock that stands still unless it is told that time passes; the day is that of the system.
struct ManualClock {
    started: Instant,
    passed: Mutex<Duration>,
}

impl Clock for ManualClock {
    fn now_unix(&self) -> i64 {
        SystemClock.now_unix()
    }

    fn now_instant(&self) -> Instant {
        self.started + *self.passed.lock().unwrap()
    }
}

fn place_of(widget: &WidgetRef<'_, dyn Widget>) -> Rect {
    let place = widget.ctx().border_box();
    Rect::from_origin_size(widget.ctx().to_window(place.origin()), place.size())
}

/// The backend with the sample chats. It does something only when it is asked to.
struct Demo {
    runs: Pin<Box<dyn Future<Output = ()>>>,
    commands: UnboundedSender<BackendCommand>,
    events: UnboundedReceiver<BackendEvent>,
}

/// The app without a backend, or with that of the sample chats.
pub(crate) struct Window {
    pub(crate) state: AppState,
    view: Root,
    view_state: RootState,
    ctx: ViewCtx,
    harness: TestHarness<Passthrough>,
    asked: UnboundedReceiver<Outgoing>,
    store: Arc<Store>,
    clock: Arc<ManualClock>,
    demo: Option<Demo>,
}

impl Window {
    /// The window with the sample chats, none of them open.
    pub(crate) fn with_chats() -> Self {
        let mut window = Self::new(1.0);
        let (commands, asked) = unbounded_channel();
        let (tell, events) = unbounded_channel();
        window.demo = Some(Demo {
            runs: Box::pin(run_demo_backend(Arc::clone(&window.store), asked, tell)),
            commands,
            events,
        });
        window.settle();
        window
    }

    /// The window with this theme, and `message` at the end of Alice's chat.
    pub(crate) fn showing(theme: &str, message: MessageEntry) -> Self {
        Self::showing_all(theme, vec![message])
    }

    /// The same with these `messages`.
    pub(crate) fn showing_all(theme: &str, messages: Vec<MessageEntry>) -> Self {
        let mut window = Self::with_chats();
        window.theme_is(theme);
        window.clicks("Alice");
        window.has_no_backend();
        let store = &window.state.session.store;
        store.open_chat_messages().insert_messages(messages);
        window.act(Action::Backend(BackendEvent::StoreUpdated {
            sidebar: false,
            timeline: true,
        }));
        window.asked();
        window
    }

    /// The window while the backend asks `prompt` of who signs in.
    pub(crate) fn signing_in(prompt: AuthPrompt) -> Self {
        Self::signing_in_at(1.0, prompt)
    }

    /// [`Self::signing_in`] on a screen with `scale` pixels for each logical one.
    pub(crate) fn signing_in_at(scale: f64, prompt: AuthPrompt) -> Self {
        let mut window = Self::new(scale);
        window.act(Action::Backend(BackendEvent::AuthPrompt(prompt)));
        window
    }

    /// The window just after it opened.
    fn new(scale: f64) -> Self {
        let dir = if cfg!(windows) {
            "C:/nonexistent"
        } else {
            "/nonexistent"
        };
        let home = |name: &str| (name == "HOME").then(|| OsString::from(dir));
        let settings = SharedSettings::resolve(SharedCliOverrides::default(), &home).unwrap();
        let (commands, _) = unbounded_channel();
        let ((_, events), (_, pressed), (_, themes)) = (
            unbounded_channel(),
            unbounded_channel(),
            unbounded_channel(),
        );
        // Those of the system stay there
        let (fonts, _) = channel();
        let store = Arc::new(Store::default());
        let backend = (commands, events);
        let shared = Arc::clone(&store);
        let clock = Arc::new(ManualClock {
            started: Instant::now(),
            passed: Mutex::default(),
        });
        let time = Arc::clone(&clock) as Arc<dyn Clock>;
        let mut state = AppState::new(settings, shared, backend, pressed, themes, fonts, time);
        let asked = state.backend.take().unwrap().requests;
        // The frame isn't tgrs's, whatever the theme asks for, unless a test says so
        state.window_look.decorated = true;
        // Or else Masonry writes a log to a file; the first test has set it for all
        let _ = tracing::subscriber::set_global_default(tracing::subscriber::NoSubscriber::new());
        let runtime = Arc::new(Runtime::new().unwrap());
        let mut ctx = ViewCtx::new(Arc::new(NoProxy), runtime);
        let view = app_logic(&mut state).boxed();
        let (root, view_state) = view.build(&mut ctx, &mut state);
        let size = LogicalSize::new(SIZE.0, SIZE.1);
        let params = TestHarnessParams::default()
            .with_size(size)
            .with_scale(scale);
        let properties = default_properties(state.theme);
        let mut harness = TestHarness::create_with(properties, root.new_widget, params);
        let dots = Blob::new(Arc::new(DOTS_FILE));
        harness.render_root().register_fonts(dots);
        Self {
            state,
            view,
            view_state,
            ctx,
            harness,
            asked,
            store,
            clock,
            demo: None,
        }
    }

    /// Nothing answers the commands from now on: they are there to be looked at.
    pub(crate) fn has_no_backend(&mut self) {
        self.demo = None;
    }

    /// Something happens in the session.
    pub(crate) fn act(&mut self, action: Action) {
        self.state.dispatch(action);
        self.rebuild();
        self.settle();
    }

    /// The backend task tells of `event`.
    pub(crate) fn hears(&mut self, event: XEvent) {
        self.state.handle(event);
        self.rebuild();
        self.settle();
    }

    /// `theme.toml` holds `file` now.
    pub(crate) fn theme_is(&mut self, file: &str) {
        self.takes(file);
        self.settle();
    }

    /// The same, and nothing that this asks for happens yet.
    pub(crate) fn takes(&mut self, file: &str) {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("theme.toml");
        let mut watch = Watch::new(path.clone(), dir.path().to_owned());
        std::fs::write(path, file).unwrap();
        let change = watch.look().expect("the file is new");
        self.state.handle(XEvent::Theme(change));
        let properties = Arc::clone(&self.state.properties);
        self.harness.set_default_properties(properties);
        self.rebuild();
    }

    fn rebuild(&mut self) {
        let next = app_logic(&mut self.state).boxed();
        self.harness.edit_root_widget(|mut root| {
            self.ctx.reset_changed_props();
            self.ctx.reset_changed_transforms();
            next.rebuild(
                &self.view,
                &mut self.view_state,
                &mut self.ctx,
                root.reborrow_mut(),
                &mut self.state,
            );
        });
        self.view = next;
    }

    /// Lets everything happen that was asked for.
    fn settle(&mut self) {
        self.hand_over();
        while self.demo_answers() {
            self.rebuild();
            self.hand_over();
        }
    }

    /// Hands the app's commands to the sample chats, and their events to the app; whether there
    /// were any.
    fn demo_answers(&mut self) -> bool {
        let Some(demo) = &mut self.demo else {
            return false;
        };
        while let Ok(asked) = self.asked.try_recv() {
            if let Outgoing::Command(command) = asked {
                let _ = demo.commands.send(command);
            }
        }
        let _ = demo
            .runs
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()));
        let events: Vec<_> = std::iter::from_fn(|| demo.events.try_recv().ok()).collect();
        let any = !events.is_empty();
        for event in events {
            self.state.handle(XEvent::Backend(event));
        }
        any
    }

    /// Hands the widgets' actions to the views, until there are no more.
    fn hand_over(&mut self) {
        while let Some((action, widget)) = self.harness.pop_action_erased() {
            let Some(path) = self.ctx.get_id_path(widget).cloned() else {
                continue;
            };
            let environment = std::mem::take(self.ctx.environment());
            let mut message = MessageCtx::new(environment, path, DynMessage(action));
            let result = self.harness.edit_root_widget(|root| {
                self.view
                    .message(&mut self.view_state, &mut message, root, &mut self.state)
            });
            let (environment, _, _) = message.finish();
            *self.ctx.environment() = environment;
            if matches!(result, MessageResult::Action(())) {
                self.rebuild();
            }
        }
    }

    /// Types `text` where the focus is.
    pub(crate) fn types(&mut self, text: &str) {
        self.harness.keyboard_type_chars(text);
        self.settle();
    }

    /// Presses `key` where the focus is.
    pub(crate) fn presses(&mut self, key: Key) {
        self.harness.process_text_event(TextEvent::key_down(key));
        self.settle();
    }

    /// Lets `key` go where the focus is.
    pub(crate) fn releases(&mut self, key: Key) {
        self.harness.process_text_event(TextEvent::key_up(key));
        self.settle();
    }

    /// Presses `Escape`: what has the focus hears of it first, and then the app.
    pub(crate) fn escapes(&mut self) {
        self.presses(Key::Named(NamedKey::Escape));
        let shortcut = KeyPress::Shortcut(Action::Dismiss);
        self.state.handle(XEvent::Shortcut(shortcut));
        self.rebuild();
        self.settle();
    }

    /// Pastes `text` where the focus is.
    pub(crate) fn pastes(&mut self, text: &str) {
        let pasted = TextEvent::ClipboardPaste(text.to_owned());
        self.harness.process_text_event(pasted);
        self.settle();
    }

    /// Moves the pointer to `place` in the window.
    pub(crate) fn points_at(&mut self, place: Point) {
        self.harness.mouse_move(place);
        self.settle();
    }

    /// Clicks in the middle of what says `text`.
    pub(crate) fn clicks(&mut self, text: &str) {
        let place = self.place(text);
        let place = place.unwrap_or_else(|| panic!("{text:?} isn't in {:#?}", self.texts()));
        self.clicks_at(place.center());
    }

    /// Clicks with the right button in the middle of what says `text`.
    pub(crate) fn asks_for_menu_of(&mut self, text: &str) {
        let place = self.place(text).expect("it is there");
        self.harness.mouse_move(place.center());
        let button = Some(PointerButton::Secondary);
        self.harness.mouse_button_press(button);
        self.harness.mouse_button_release(button);
        self.settle();
    }

    /// Clicks at `place` in the window.
    pub(crate) fn clicks_at(&mut self, place: Point) {
        self.drags(place, place);
    }

    /// Drags what is at `from` to `to`.
    pub(crate) fn drags(&mut self, from: Point, to: Point) {
        self.holds(from);
        self.harness.mouse_move(to);
        self.settle();
        self.lets_go();
    }

    /// Presses what is at `place`, and goes on.
    pub(crate) fn holds(&mut self, place: Point) {
        self.harness.mouse_move(place);
        self.harness
            .mouse_button_press(Some(PointerButton::Primary));
        self.settle();
    }

    /// Doesn't any more.
    pub(crate) fn lets_go(&mut self) {
        self.harness
            .mouse_button_release(Some(PointerButton::Primary));
        self.settle();
    }

    /// Turns the mouse's wheel at `place` by so many pixels: up, if that is less than none.
    pub(crate) fn scrolls(&mut self, place: Point, by: f64) {
        self.harness.mouse_move(place);
        self.harness.mouse_wheel(Vec2::new(0.0, -by));
        self.settle();
    }

    /// Lets `ms` go by for what moves, and for what comes and goes by itself.
    pub(crate) fn waits(&mut self, ms: u64) {
        *self.clock.passed.lock().unwrap() += Duration::from_millis(ms);
        self.hears(XEvent::Tick);
        self.harness.animate_ms(ms);
        self.settle();
    }

    /// What the pointer looks like.
    pub(crate) fn cursor(&self) -> CursorIcon {
        self.harness.cursor_icon()
    }

    /// What the window looks like, pixel after pixel.
    pub(crate) fn picture(&mut self) -> Vec<u8> {
        self.harness.render().into_raw()
    }

    /// The brightness of the pixels through the middle of `place`, from its left to its right.
    pub(crate) fn row(&mut self, place: Rect) -> Vec<u8> {
        let scale = self.harness.render_root().scale_factor();
        let picture = self.harness.render();
        let at = |logical: f64| (logical * scale).round() as u32;
        let row = at(place.center().y);
        let pixels = (at(place.x0)..at(place.x1)).map(|x| picture.get_pixel(x, row));
        pixels.map(|pixel| pixel.0[1]).collect()
    }

    /// Everything that can be read, and where it is.
    pub(crate) fn texts(&self) -> Vec<(String, Rect)> {
        let mut texts = Vec::new();
        self.each(&mut |widget| {
            let reads = widget.downcast::<Label>().is_some()
                || widget.downcast::<LineWidget>().is_some()
                || widget.downcast::<NoticeWidget>().is_some()
                || widget.downcast::<MessageTextWidget>().is_some()
                || widget.downcast::<TextArea<true>>().is_some()
                || widget.downcast::<WindowPartWidget>().is_some();
            if reads && let Some(text) = widget.get_debug_text() {
                texts.push((text, place_of(widget)));
            }
        });
        texts
    }

    /// Whether something is there for every icon that is shown, and at least one is.
    pub(crate) fn has_its_icons(&self) -> bool {
        let shapes = self.shapes();
        !shapes.is_empty() && !shapes.contains(&0)
    }

    /// Of how many shapes each drawing is.
    pub(crate) fn shapes(&self) -> Vec<usize> {
        let mut shapes = Vec::new();
        self.each(&mut |widget| {
            if let Some(icon) = widget.downcast::<DrawingWidget>() {
                shapes.push(icon.inner().drawing().shapes());
            }
        });
        shapes
    }

    /// Where the buttons are.
    pub(crate) fn buttons(&self) -> Vec<Rect> {
        let mut places = Vec::new();
        self.each(&mut |widget| {
            let button = widget.downcast::<PushButton>().is_some();
            places.extend(button.then(|| place_of(widget)));
        });
        places
    }

    /// Where the first thing is that is `wide`.
    pub(crate) fn as_wide_as(&self, wide: f64) -> Option<Rect> {
        self.all_as_wide_as(wide).first().copied()
    }

    /// Where everything is that is `wide`.
    pub(crate) fn all_as_wide_as(&self, wide: f64) -> Vec<Rect> {
        let mut found = Vec::new();
        self.each(&mut |widget| {
            found.extend(Some(place_of(widget)).filter(|place| place.width() == wide));
        });
        found
    }

    /// Calls `look` with everything there is to see, from the outside in.
    fn each(&self, look: &mut impl FnMut(&WidgetRef<'_, dyn Widget>)) {
        fn go(
            widget: &WidgetRef<'_, dyn Widget>,
            look: &mut impl FnMut(&WidgetRef<'_, dyn Widget>),
        ) {
            if widget.ctx().is_stashed() {
                return;
            }
            look(widget);
            for child in widget.children() {
                go(&child, look);
            }
        }
        go(&self.harness.root_widget().as_dyn(), look);
    }

    /// What the app hears of.
    pub(crate) fn heard(&self) -> Vec<WidgetId> {
        let mut heard = Vec::new();
        self.each(&mut |widget| {
            heard.extend(Some(widget.id()).filter(|id| self.ctx.get_id_path(*id).is_some()));
        });
        heard
    }

    /// How many of `widgets` are gone, and how many of those the app would still hear of.
    pub(crate) fn gone(&self, widgets: &[WidgetId]) -> (usize, usize) {
        let gone = widgets
            .iter()
            .filter(|id| self.harness.try_get_widget_with_id(**id).is_none());
        let heard = gone
            .clone()
            .filter(|id| self.ctx.get_id_path(**id).is_some());
        (gone.count(), heard.count())
    }

    /// Where the first thing is that says `text`, alone or in more.
    pub(crate) fn place(&self, text: &str) -> Option<Rect> {
        let mut texts = self.texts().into_iter();
        texts.find_map(|(says, place)| says.contains(text).then_some(place))
    }

    /// What was asked of the backend since the last time.
    pub(crate) fn asked(&mut self) -> Vec<BackendCommand> {
        std::iter::from_fn(|| self.asked.try_recv().ok())
            .filter_map(|asked| match asked {
                Outgoing::Command(command) => Some(command),
                _ => None,
            })
            .collect()
    }

    /// In how many milliseconds the app wants to look at what comes and goes by itself, if it
    /// asked for that since the last time.
    pub(crate) fn looks_in(&mut self) -> Option<u128> {
        let asked = std::iter::from_fn(|| self.asked.try_recv().ok());
        let times = asked.filter_map(|asked| match asked {
            Outgoing::TickIn(time) => Some(time.as_millis()),
            _ => None,
        });
        times.last()
    }

    /// The pictures of people and chats that were asked for since the last time.
    pub(crate) fn photos_asked_for(&mut self) -> Vec<PathBuf> {
        std::iter::from_fn(|| self.asked.try_recv().ok())
            .filter_map(|asked| match asked {
                Outgoing::DecodePhoto(path) => Some(path),
                _ => None,
            })
            .collect()
    }
}
