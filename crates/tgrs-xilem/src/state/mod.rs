//! The Xilem app's state: one shared [`Session`] plus what only Xilem needs (the theme,
//! decoded pictures, what moves, where the timeline should jump, the QR tree).

mod moving;
mod turning;

use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::Sender,
    },
    time::{Duration, Instant},
};

use tgrs_app::{
    bridge::{BackendCommand, BackendEvent},
    player::{Spot, Stage, frame_size},
    qr::Qr,
    session::{
        Action, Clock, Input, Menu, Part, Session, SessionConfig,
        shortcuts::{ComposerKey, apply_composer_format, format_all},
        timeline::{TimelineChange, TimelineScroll},
        view_model::{
            chat::{ChatVm, sliding::Sliding},
            chat_list::ChatListVm,
        },
    },
    settings::SharedSettings,
    theme::{chat::Previews, motion::Chat, watch::Change},
};
use tgrs_client::store::Store;
use tgrs_xilem_ui::{
    atoms::{laid_out::Heights, moving::Shown, picture::Logo},
    icons::Drawing,
    molecules::popup::Corner,
    tokens::Theme,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};
use xilem::{
    ImageBrush, WindowId,
    masonry::{
        core::DefaultProperties,
        kurbo::{Rect, Size},
        parley::FontContext,
    },
};

use self::moving::Moving;
pub use self::moving::Seen;
use self::turning::Turned;
use crate::{
    screens::chat::Reacting,
    theme::{Look, look},
};

/// Decoded pictures kept (normal, low memory).
const PREVIEWS: (usize, usize) = (32, 12);
/// Pictures of people and chats kept (normal, low memory).
const PHOTOS: (usize, usize) = (512, 128);
/// Decoded minithumbnails kept before the cache starts over.
const MINITHUMBNAILS: usize = 128;
/// What of `theme.toml` it draws that the session has to know.
const PARTS: &[Part] = &[
    Part::SignIn,
    Part::Qr,
    Part::Initials,
    Part::ChatList,
    Part::Dates,
    Part::OwnIcons,
    Part::Statuses,
    Part::Pinned,
    Part::SenderNames,
    Part::Pictures,
    Part::Amounts,
    Part::Files,
    Part::Loading,
    Part::Bare,
    Part::PictureTime,
    Part::BotButtons,
    Part::Beside,
    Part::Menus,
    Part::Profile,
    Part::ProfileIds,
];

/// What the keys are for besides the widget with the focus, as the app tells its window.
#[derive(Debug, Default)]
pub struct KeysFor {
    /// The composer shows what its text can go on with, which some choose from.
    pub suggestions: AtomicBool,
    /// Something is asked in a box over the window, which takes all of them.
    pub question: AtomicBool,
}

/// What a key press found on its way to the text boxes.
#[derive(Debug)]
pub enum KeyPress {
    /// A shortcut.
    Shortcut(Action),
    /// A key of the composer, if that has the focus.
    Composer(ComposerKey),
    /// Context-aware `Ctrl+K`: insert link in a non-empty focused composer, else focus search.
    CtrlK,
    /// `Ctrl+Enter`: sends when `[app] send_with_ctrl_enter` is enabled.
    CtrlEnter,
    /// No key: the window is like this now.
    Window(WindowLook),
}

/// How the window is, which the desktop has a say in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowLook {
    /// Somebody works in it.
    pub active: bool,
    /// It is as large as the screen, with a frame.
    pub maximized: bool,
    /// It is all of the screen.
    pub full_screen: bool,
    /// The desktop draws the frame.
    pub decorated: bool,
}

impl Default for WindowLook {
    fn default() -> Self {
        Self {
            active: true,
            maximized: false,
            full_screen: false,
            decorated: false,
        }
    }
}

/// What the app asks of its backend task.
#[derive(Debug)]
pub enum Outgoing {
    /// A command for the shared backend.
    Command(BackendCommand),
    /// Decode this picture.
    Decode(PathBuf),
    /// Decode this picture of a person or a chat.
    DecodePhoto(PathBuf),
    /// Decode this one as it is, for the background.
    DecodeBackground(PathBuf),
    /// Decode a static `[[decorations]]` image.
    DecodeDecoration(PathBuf),
    /// Decode this one instead of the app's mark.
    DecodeLogo(PathBuf),
    /// Send a [`XEvent::Tick`] after this time, for the next one may be too late.
    TickIn(Duration),
}

/// What the backend task tells the app.
#[derive(Debug)]
pub enum XEvent {
    /// An event of the shared backend.
    Backend(BackendEvent),
    /// A picture decoded.
    #[cfg_attr(
        not(feature = "media-preview"),
        expect(dead_code, reason = "only media-preview decodes pictures")
    )]
    Decoded(PathBuf, ImageBrush),
    /// The picture of a person or a chat decoded.
    #[cfg_attr(
        not(feature = "media-preview"),
        expect(dead_code, reason = "only media-preview decodes pictures")
    )]
    Photo(PathBuf, ImageBrush),
    /// The background's picture decoded.
    #[cfg_attr(
        not(feature = "media-preview"),
        expect(dead_code, reason = "only media-preview decodes pictures")
    )]
    Background(PathBuf, ImageBrush),
    /// A static `[[decorations]]` picture decoded.
    #[cfg_attr(
        not(feature = "media-preview"),
        expect(dead_code, reason = "only media-preview decodes pictures")
    )]
    Decoration(PathBuf, ImageBrush),
    /// The theme's logo decoded.
    Logo(PathBuf, Logo),
    /// A keyboard shortcut was pressed.
    Shortcut(KeyPress),
    /// Time to look what is over.
    Tick,
    /// The desktop asks for less to move, or not any more.
    LessMotion(bool),
    /// `theme.toml` was saved.
    Theme(Change),
}

/// What the backend task passes on: the app's requests, and the backend's channels.
#[derive(Debug)]
pub struct BackendChannels {
    /// What the app asks for.
    pub requests: UnboundedReceiver<Outgoing>,
    /// The backend's commands.
    pub commands: UnboundedSender<BackendCommand>,
    /// The backend's events.
    pub events: UnboundedReceiver<BackendEvent>,
    /// What the keyboard shortcuts pressed do.
    pub shortcuts: UnboundedReceiver<KeyPress>,
    /// What became of `theme.toml`.
    pub themes: UnboundedReceiver<Change>,
}

/// The app's state.
pub struct AppState {
    /// The resolved settings.
    pub settings: SharedSettings,
    /// The design tokens.
    pub theme: Theme,
    /// How Masonry's widgets look.
    pub properties: Arc<DefaultProperties>,
    /// The shared session.
    pub session: Session,
    /// The window.
    pub window: WindowId,
    /// How it is.
    pub window_look: WindowLook,
    /// It was opened as one that may be transparent, as only then its corners can be round.
    pub rounds: bool,
    /// The size of what is drawn in it, without the bar at its top.
    pub size: Size,
    /// How wide the chat is.
    pub chat_width: f64,
    /// How wide the panel was whose splitter is dragged, when that was taken.
    pub panel_was: f32,
    /// The window is open.
    pub running: bool,
    /// The channels of the backend task, taken when it starts.
    pub backend: Option<BackendChannels>,
    /// The chat list as drawn, refreshed once per rebuild for the virtual list.
    pub chat_list: Option<ChatListVm>,
    /// The timeline row (counted from the bottom) to scroll to.
    pub timeline_jump_to: Option<usize>,
    /// The stickers and GIFs that move.
    moving: Stage<Moving>,
    /// What the event loop knows of the window.
    pub seen: Arc<Seen>,
    /// The text box that got the focus last, and how often one was given it.
    focus: (Option<Input>, u64),
    /// The lowest row of the messages that is in view, where the newest is 0.
    pub seen_from: usize,
    /// How high those rows are.
    pub heights: Heights,
    /// The text box that is typed in.
    pub focused: Option<Input>,
    /// The last one that was.
    typed: Option<Input>,
    /// What the keys are for.
    pub keys: Arc<KeysFor>,
    /// What the open menu is at, in the window.
    pub menu_at: Rect,
    /// Where the emoji, stickers and GIFs are.
    pub picker_at: Corner,
    /// The menu has heard of an `Escape` that is still to come here as a shortcut.
    escaped: bool,
    /// Where the caret goes in a text box whose text the session made another of.
    pub caret: Option<usize>,
    /// The password that is typed can be read.
    pub show_secret: bool,
    /// The cell of a code that the next digit goes to, if there are digits in those before it.
    pub code_at: usize,
    /// The pointer is over what tells of the connection while somebody signs in.
    pub connection_pointed: bool,
    /// The pages of signing in that turn.
    pub turned: Turned,
    /// What is only there at times in the open chat.
    pub sliding: Sliding,
    /// The time by the frames in which something of that moved.
    frame: Instant,
    /// The message under the pointer, if something of that is seen only then.
    pub pointed: Option<i64>,
    /// The buttons at the corners of messages.
    pub reacting: Reacting,
    /// Where the fonts of a theme go.
    fonts: Sender<FontContext>,
    tx: UnboundedSender<Outgoing>,
    previews: HashMap<PathBuf, ImageBrush>,
    preview_order: VecDeque<PathBuf>,
    preview_requested: HashSet<PathBuf>,
    /// The pictures of people and chats; `None` while one is decoded.
    photos: HashMap<PathBuf, Option<ImageBrush>>,
    minithumbnails: [HashMap<String, ImageBrush>; 2],
    /// The picture behind the messages, once it is decoded.
    pub background: Option<ImageBrush>,
    /// Decoded still pictures for `[[decorations]]`, keyed by path.
    pub decorations: HashMap<PathBuf, ImageBrush>,
    /// The picture instead of the app's mark, once it is decoded.
    pub logo: Option<Logo>,
    qr: Option<(Qr, Arc<Drawing>)>,
}

impl xilem::AppState for AppState {
    fn keep_running(&self) -> bool {
        self.running
    }
}

impl AppState {
    /// The state before the event loop starts, which gets the theme's `fonts`; the time is that of
    /// `clock`.
    pub fn new(
        settings: SharedSettings,
        store: Arc<Store>,
        (commands, events): (
            UnboundedSender<BackendCommand>,
            UnboundedReceiver<BackendEvent>,
        ),
        shortcuts: UnboundedReceiver<KeyPress>,
        themes: UnboundedReceiver<Change>,
        fonts: Sender<FontContext>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let look = look(&settings.theme);
        let _ = fonts.send(look.fonts);
        let (tx, requests) = tokio::sync::mpsc::unbounded_channel();
        let config = SessionConfig::from(&settings).drawing(PARTS, &settings.theme);
        let session = Session::new(store, config, clock);
        let size = Size::new(settings.gui.window_width, settings.gui.window_height);
        let rounds = settings.theme.window.is_framed_here();
        let state = Self {
            settings,
            theme: look.theme,
            properties: look.properties,
            session,
            window: WindowId::next(),
            window_look: WindowLook::default(),
            rounds,
            size,
            chat_width: 0.0,
            panel_was: 0.0,
            running: true,
            backend: Some(BackendChannels {
                requests,
                commands,
                events,
                shortcuts,
                themes,
            }),
            chat_list: None,
            timeline_jump_to: None,
            moving: moving::stage(),
            seen: Arc::default(),
            focus: (None, 0),
            seen_from: 0,
            heights: Heights::default(),
            focused: None,
            typed: None,
            keys: Arc::default(),
            menu_at: Rect::ZERO,
            picker_at: Corner::default(),
            escaped: false,
            caret: None,
            show_secret: false,
            code_at: 0,
            connection_pointed: false,
            turned: Turned::default(),
            sliding: Sliding::default(),
            frame: Instant::now(),
            pointed: None,
            reacting: Reacting::default(),
            fonts,
            tx,
            previews: HashMap::new(),
            preview_order: VecDeque::new(),
            preview_requested: HashSet::new(),
            photos: HashMap::new(),
            minithumbnails: Default::default(),
            background: None,
            decorations: HashMap::new(),
            logo: None,
            qr: None,
        };
        state.ask_for_pictures();
        state
    }

    /// Asks for the pictures of the theme.
    fn ask_for_pictures(&self) {
        if let Some(path) = &self.settings.theme.logo {
            let _ = self.tx.send(Outgoing::DecodeLogo(path.clone()));
        }
        if let Some(path) = &self.settings.theme.background.image {
            let _ = self.tx.send(Outgoing::DecodeBackground(path.clone()));
        }
        for dec in &self.settings.theme.decorations {
            let ext = dec
                .image
                .extension()
                .and_then(|e| e.to_str())
                .map(str::to_ascii_lowercase);
            if !matches!(ext.as_deref(), Some("tgs" | "webm" | "mp4")) {
                let _ = self.tx.send(Outgoing::DecodeDecoration(dec.image.clone()));
            }
        }
    }

    /// Runs `action` through the session and applies what it asks for. Text boxes read
    /// the session's text, so the new texts in the effects need nothing here.
    pub fn dispatch(&mut self, action: Action) {
        self.caret = None;
        let had_menu = self.session.menu.is_some();
        let page = self.page_before(&action);
        let pointed = matches!(action, Action::PointedAt(..));
        let fx = self.session.update(action);
        self.turn_page(page);
        if fx.quit {
            self.running = false;
        }
        for cmd in fx.commands {
            let _ = self.tx.send(Outgoing::Command(cmd));
        }
        if pointed && let Some(time) = self.session.next_change() {
            let _ = self.tx.send(Outgoing::TickIn(time));
        }
        if let Some(TimelineChange::Reset { .. }) = fx.timeline {
            self.timeline_jump_to = Some(0);
        }
        let rows = self.session.timeline.rows.len();
        match fx.scroll {
            Some(TimelineScroll::Row(row)) if row < rows => {
                self.timeline_jump_to = Some(rows - 1 - row);
            }
            Some(TimelineScroll::Bottom) => self.timeline_jump_to = Some(0),
            _ => {}
        }
        // A menu gives back the focus it took
        let closed = had_menu && self.session.menu.is_none();
        if let Some(input) = fx.focus.or(self.typed.filter(|_| closed)) {
            self.focus = (Some(input), self.focus.1 + 1);
        }
        if fx.media_evicted {
            let kept: HashSet<&PathBuf> = self.session.media.files.values().collect();
            self.previews.retain(|p, _| kept.contains(p));
            self.preview_order.retain(|p| kept.contains(p));
            self.preview_requested.retain(|p| kept.contains(p));
            self.minithumbnails = Default::default();
        }
        self.tell_keys();
    }

    /// Tells the window what its keys are for now.
    fn tell_keys(&self) {
        let suggests = self.is_composing() && self.session.composer_autocomplete().is_some();
        self.keys.suggestions.store(suggests, Ordering::Relaxed);
        let asks = self.session.question.is_some();
        self.keys.question.store(asks, Ordering::Relaxed);
    }

    /// Draws with what `theme.toml` holds now, if it can be used.
    fn follow_theme(&mut self, change: Change) {
        self.session.tell_theme(&change);
        if let Change::Theme(theme, _) = change {
            let Look {
                theme: tokens,
                properties,
                fonts,
            } = look(&theme);
            let still = self.theme.motion.still;
            (self.theme, self.properties) = (tokens, properties);
            self.theme.motion.still = still;
            let _ = self.fonts.send(fonts);
            let sounds_changed = self.settings.theme.sounds != theme.sounds;
            self.settings.theme = *theme;
            if sounds_changed {
                let _ = self
                    .tx
                    .send(Outgoing::Command(BackendCommand::SetThemeSounds(
                        self.settings.theme.sounds.clone(),
                    )));
            }
            // Decoded again even if it has the same name: the file may have changed too
            if self.settings.theme.background.image.is_none() {
                self.background = None;
            }
            if self.settings.theme.logo.is_none() {
                self.logo = None;
            }
            self.decorations.clear();
            self.ask_for_pictures();
        }
    }

    /// Opens `menu` under what is `at` this place in the window.
    pub fn open_menu(&mut self, menu: Menu, at: Rect) {
        self.menu_at = at;
        self.dispatch(Action::OpenMenu(menu));
    }

    /// Opens the emoji, stickers and GIFs at the button that is `at` this place in the window, or
    /// closes them.
    pub fn toggle_picker(&mut self, at: Rect) {
        self.picker_at = Corner::of(at, self.size);
        self.dispatch(Action::TogglePicker);
    }

    /// The open menu closes by `Escape` if it `closes`, or else only that beside it.
    pub fn menu_escaped(&mut self, closes: bool) {
        self.escaped = true;
        if closes {
            self.dispatch(Action::CloseMenu);
        }
    }

    fn composer_key(&mut self, key: ComposerKey) {
        let text = &self.session.composer.text;
        match key {
            ComposerKey::EditLast if text.is_empty() => self.dispatch(Action::EditLastOwn),
            ComposerKey::EditLast => {}
            ComposerKey::Paste => self.dispatch(Action::PasteIfNoText),
            // Masonry doesn't tell what is selected
            ComposerKey::Marks(marks) => {
                let text = format_all(text, marks);
                self.dispatch(Action::SetComposerText(text));
            }
            other => {
                let len = text.len();
                if let Some((text, _)) = apply_composer_format(text, 0..len, other) {
                    self.dispatch(Action::SetComposerText(text));
                }
            }
        }
    }

    /// `input` got (`gained`) or lost the focus.
    pub fn focus_moved(&mut self, input: Input, gained: bool) {
        if gained {
            (self.focused, self.typed) = (Some(input), Some(input));
        } else if self.focused == Some(input) {
            self.focused = None;
        }
        self.tell_keys();
    }

    /// The composer has the focus.
    fn is_composing(&self) -> bool {
        self.focused == Some(Input::Composer)
    }

    /// The focus request of `input`'s text box, for `focus_on`: 0 when another has it.
    pub fn focus_request(&self, input: Input) -> u64 {
        if self.focus.0 == Some(input) {
            self.focus.1
        } else {
            0
        }
    }

    /// Applies what the backend task said.
    pub fn handle(&mut self, event: XEvent) {
        match event {
            XEvent::Backend(ev) => self.dispatch(Action::Backend(ev)),
            XEvent::Decoded(path, picture) => {
                let max = self.most(PREVIEWS);
                while self.previews.len() >= max {
                    let Some(oldest) = self.preview_order.pop_front() else {
                        break;
                    };
                    self.previews.remove(&oldest);
                    self.preview_requested.remove(&oldest);
                }
                self.preview_order.push_back(path.clone());
                self.previews.insert(path, picture);
            }
            XEvent::Photo(path, picture) => {
                self.photos.insert(path, Some(picture));
            }
            // Not if the theme has another by now
            XEvent::Background(path, picture) => {
                if self.settings.theme.background.image.as_ref() == Some(&path) {
                    self.background = Some(picture);
                }
            }
            XEvent::Logo(path, picture) => {
                if self.settings.theme.logo.as_ref() == Some(&path) {
                    self.logo = Some(picture);
                }
            }
            XEvent::Decoration(path, picture) => {
                if self
                    .settings
                    .theme
                    .decorations
                    .iter()
                    .any(|dec| dec.image == path)
                {
                    self.decorations.insert(path, picture);
                }
            }
            XEvent::Shortcut(KeyPress::Shortcut(Action::Dismiss)) if self.escaped => {
                self.escaped = false;
            }
            XEvent::Shortcut(KeyPress::Shortcut(action)) => self.dispatch(action),
            XEvent::Shortcut(KeyPress::Composer(key)) if self.is_composing() => {
                self.composer_key(key);
            }
            XEvent::Shortcut(KeyPress::Composer(_)) => {}
            XEvent::Shortcut(KeyPress::CtrlK) => {
                if self.is_composing() && !self.session.composer.text.trim().is_empty() {
                    self.composer_key(ComposerKey::InsertLink);
                } else {
                    self.dispatch(Action::FocusChatFilter);
                }
            }
            XEvent::Shortcut(KeyPress::CtrlEnter) => {
                if self.is_composing() && self.session.send_with_ctrl_enter() {
                    self.dispatch(Action::SendComposer);
                }
            }
            XEvent::Shortcut(KeyPress::Window(look)) => self.window_look = look,
            XEvent::Theme(change) => self.follow_theme(change),
            XEvent::LessMotion(less) => self.theme.motion.still = less,
            XEvent::Tick => {
                if self.session.next_change() == Some(Duration::ZERO) {
                    self.dispatch(Action::TimePassed);
                }
            }
        }
    }

    /// Whether the bar at the top of the window is tgrs's. That is up to the desktop, which the
    /// theme only asks for it.
    pub fn has_title(&self) -> bool {
        let look = self.window_look;
        self.settings.theme.window.is_framed_here() && !look.decorated && !look.full_screen
    }

    /// The window is about to be drawn: stops what moved and isn't seen any more, and lets the
    /// rest stand still where nobody looks at it.
    pub fn see_what_moves(&self) {
        self.moving.begin();
        let still = !self.seen.is_active() || self.theme.motion.still;
        self.moving
            .pause(still || self.session.is_chat_covered(), still);
    }

    /// The end of the messages is in view, or near enough.
    pub fn is_at_bottom(&self) -> bool {
        let after = self.theme.spacing.corner_after as f32;
        let within = self.session.end_within(after);
        self.heights.of_first(self.seen_from) <= f64::from(within)
    }

    /// The open chat is about to be drawn as `vm` says: what has come or gone in it may slide.
    pub fn follow_chat(&mut self, vm: Option<&ChatVm>) {
        let theme = &self.settings.theme;
        let slides = theme.motion.chat == Chat::Slide && !self.theme.motion.still;
        let look = theme.chat.corner_buttons;
        self.sliding.follow(vm, look, self.frame, slides);
    }

    /// Something slides, and this much time has passed since the last frame.
    pub fn frame_passed(&mut self, time: Duration) {
        self.frame += time;
    }

    /// Plays a moving decoration image via [`Stage`] and returns a [`Shown`] stream.
    pub fn decoration_shown(
        &self,
        dec: &tgrs_app::theme::decorations::Decoration,
    ) -> Option<Shown> {
        let still = self.decorations.get(&dec.image).cloned();
        let frames = dec.animated.then(|| {
            let [pw, ph] = dec.size.unwrap_or([256.0, 256.0]);
            let scale = self.seen.scale();
            let play_size = (
                (pw * scale).ceil().max(1.0) as u32,
                (ph * scale).ceil().max(1.0) as u32,
            );
            let spot = match dec.target {
                tgrs_app::theme::decorations::Target::Chat => Spot::Chat,
                tgrs_app::theme::decorations::Target::Chats
                | tgrs_app::theme::decorations::Target::Folders
                | tgrs_app::theme::decorations::Target::Window => Spot::Panel,
            };
            self.moving
                .play(&dec.image, play_size, spot)
                .screen()
                .frames()
        });
        Shown::pending(still, frames)
    }

    /// What `still`, a picture in a box of this `size`, is seen as: the sticker or GIF at
    /// `moving`, with `pixels` of its own, takes its place once it has a frame. Nothing if there
    /// is neither.
    pub fn moving(
        &self,
        still: Option<ImageBrush>,
        moving: Option<&Path>,
        pixels: (i32, i32),
        size: (f32, f32),
        covers: bool,
        spot: Spot,
    ) -> Option<Shown> {
        let frames = moving.map(|path| {
            let size = frame_size(pixels, size, covers, self.seen.scale());
            self.moving.play(path, size, spot).screen().frames()
        });
        Shown::new(still, frames)
    }

    /// The decoded picture at `path`, asking for it once when it isn't decoded yet.
    pub fn image(&mut self, path: &Path) -> Option<ImageBrush> {
        if let Some(picture) = self.previews.get(path) {
            return Some(picture.clone());
        }
        if self.preview_requested.insert(path.to_path_buf()) {
            let _ = self.tx.send(Outgoing::Decode(path.to_path_buf()));
        }
        None
    }

    /// The first of `limits`, or the second where memory is low.
    fn most(&self, limits: (usize, usize)) -> usize {
        if self.settings.app.low_memory {
            limits.1
        } else {
            limits.0
        }
    }

    /// The picture of a person or a chat at `path`, asking for it once when it isn't decoded
    /// yet.
    pub fn photo(&mut self, path: &Path) -> Option<ImageBrush> {
        if let Some(photo) = self.photos.get(path) {
            return photo.clone();
        }
        if self.photos.len() >= self.most(PHOTOS) {
            self.photos.clear();
        }
        self.photos.insert(path.to_path_buf(), None);
        let _ = self.tx.send(Outgoing::DecodePhoto(path.to_path_buf()));
        None
    }

    /// The tiny picture that came with a message, decoded once.
    pub fn minithumbnail(&mut self, base64: &str) -> Option<ImageBrush> {
        self.small(base64, false)
    }

    /// The same as it stands for the picture of a message.
    pub fn preview(&mut self, base64: &str) -> Option<ImageBrush> {
        let blurred = self.settings.theme.chat.previews == Previews::Blurred;
        self.small(base64, blurred)
    }

    fn small(&mut self, base64: &str, blurred: bool) -> Option<ImageBrush> {
        let cache = &mut self.minithumbnails[usize::from(blurred)];
        if let Some(b) = cache.get(base64) {
            return Some(b.clone());
        }
        let brush = crate::bridge::decode_minithumbnail(base64, blurred)?;
        if cache.len() >= MINITHUMBNAILS {
            cache.clear();
        }
        cache.insert(base64.to_owned(), brush.clone());
        Some(brush)
    }

    /// The picture of `qr`, made once.
    pub fn qr_picture(&mut self, qr: &Qr) -> Option<Arc<Drawing>> {
        if self.qr.as_ref().is_none_or(|(of, _)| of != qr) {
            let picture = Drawing::parse(&qr.svg())?;
            self.qr = Some((qr.clone(), Arc::new(picture)));
        }
        self.qr.as_ref().map(|(_, picture)| Arc::clone(picture))
    }
}
