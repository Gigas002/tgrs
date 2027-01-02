//! `TelegramApp`: the Rune view over one shared [`Session`]. The screens draw the session's
//! view models; what is pressed and typed in them goes through [`TelegramApp::dispatch`].
//! Rune then calls [`poll`], which does what the session asked of the window. What only Rune
//! needs stays here: the text boxes' editors, where the menu is, and the pictures.

mod moving;

use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    ops::Range,
    path::Path,
    sync::{
        Arc,
        mpsc::{Receiver, channel},
    },
    time::Duration,
};

use rune::{Cx, El, Image, ImageCache, Live, Pixels, TextEdit, Tx, WakeKey, Waker, col, el, row};
use tgrs_app::{
    bridge::{BackendCommand, BackendEvent},
    player::{Spot, frame_size},
    preview,
    qr::Qr,
    session::{
        Action, Clock, Effects, Input, Menu, Part, Session, SessionConfig,
        auth::{caret_after, turn},
        timeline::{TimelineRow, TimelineScroll},
        view_model::{decode_base64, layout::ToastAt, message::MediaVm},
    },
    settings::SharedSettings,
    theme::{
        Theme,
        chat::Previews,
        motion::{Chat, Notices, Pages},
        panels::{Panel, Side},
        watch::{Change, Watch},
    },
};
use tgrs_assets::Icon;
use tgrs_client::{ConnectionState, store::Store};
use tgrs_i18n::t;
use tgrs_rune_ui::{
    atoms::{
        label::line,
        notice::notice,
        picture::{contain, unseen},
        qr_code::{Plate, disc, qr_code},
        spinner::{spinner_around, waiting},
        text_box::{Look, composer, text_box, underlined},
    },
    molecules::{
        pages::Turn,
        title_bar::{title_bar, title_button},
    },
    tokens::{Motion, NightPalette, Size},
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender, unbounded_channel};

use self::moving::Pictures;
use crate::{
    design::{self, Families},
    screens::{Beside, across},
};

/// Decoded minithumbnails kept before the cache starts over.
const MINITHUMBNAILS: usize = 128;

/// The key of the timeline's list.
pub(crate) const TIMELINE: &str = "timeline";
/// The alarm for what changes by itself.
const TIME: WakeKey = WakeKey::new(1);
/// The alarm to stop what moved and isn't seen any more, and how often it is looked for.
const TIDY: WakeKey = WakeKey::new(2);
const TIDY_EVERY: Duration = Duration::from_secs(1);
/// How wide a drawing (SVG) behind the messages is made.
const BACKGROUND: f32 = 1920.0;
/// How wide the theme's logo is made: as wide as it is shown at most.
const LOGO: f32 = 104.0;
/// Every text box, in the order of [`Input`].
const INPUTS: [Input; 7] = [
    Input::Auth,
    Input::AuthSecondary,
    Input::AuthCallingCode,
    Input::AuthCountrySearch,
    Input::ChatFilter,
    Input::Composer,
    Input::Overlay,
];

/// What the session asked of the window, until the next [`poll`].
#[derive(Debug, Default)]
struct Asked {
    scroll: Option<TimelineScroll>,
    focus: Option<Input>,
    quit: bool,
}

/// The app in its window.
pub struct TelegramApp {
    pub(crate) settings: SharedSettings,
    pub(crate) session: Session,
    commands: UnboundedSender<BackendCommand>,
    events: UnboundedReceiver<BackendEvent>,
    /// The fonts text has; `None` for Rune's own.
    families: Option<Families>,
    /// The window has these fonts.
    families_shown: bool,
    /// What `theme.toml` holds each time it changes.
    themes: Receiver<Change>,
    asked: Asked,
    /// Actions of what can't run them, such as rows coming into view.
    later: Vec<Action>,
    edits: [TextEdit; INPUTS.len()],
    waker: Option<Waker>,
    images: Option<ImageCache>,
    /// The stickers and GIFs that move.
    moving: Option<Pictures>,
    /// How much is there of the files that are loaded in the open chat, by their messages.
    pub(crate) loaded: HashMap<i64, Live<f32>>,
    /// How many pixels of the display one of the window is.
    scale: f32,
    /// It is the window that somebody works in.
    active: bool,
    /// The system asks for nothing to move.
    still: Cell<bool>,
    /// The tiny pictures that came with the messages of the open chat, decoded once.
    minithumbnails: [RefCell<HashMap<String, Arc<[u8]>>>; 2],
    /// The theme's picture instead of tgrs's mark.
    logo: Option<Image>,
    /// The theme's picture behind the messages.
    pub(crate) background: Option<Image>,
    /// It is decoded and drawn.
    background_shown: bool,
    /// Decoded still images for `[[decorations]]`, indexed alongside `settings.theme.decorations`.
    pub(crate) decorations: Vec<Option<Image>>,
    /// Whether each decoration image has been seen decoded once.
    decorations_shown: Vec<bool>,
    /// The timeline shows its last message.
    pub(crate) at_bottom: bool,
    /// Whether it is from the next frame on.
    at_bottom_later: bool,
    /// The rows of the timeline in view.
    pub(crate) rows: Range<usize>,
    /// What the open menu is at: the pointer or a button.
    pub(crate) menu_at: [f32; 4],
    /// The button to react to a message opens up, and not down.
    pub(crate) reacts_up: bool,
    /// The entry of the menu whose own menu is open beside it.
    pub(crate) submenu: Option<usize>,
    /// The password is shown.
    pub(crate) show_secret: bool,
    /// The pointer is over what tells of the connection while somebody signs in.
    connection_pointed: bool,
    /// The field of a form that is typed in; only those that show it tell.
    pub(crate) typed_in: Option<Input>,
    /// How the open page of signing in took the place of the one before it.
    pub(crate) turn: Turn,
    /// It has just done so, and is to be seen to.
    turned: bool,
    /// A notice was shown the last time it was looked at.
    noticed: bool,
    /// Which buttons were over the messages of which chat then.
    corner: (i64, [bool; 3]),
    /// Active panel splitter drag `(panel, side, start_x, start_width)`.
    pub(crate) drag_resize: Option<(Panel, Side, f32, f32)>,
    window_title: String,
}

/// What a picture is seen as.
pub(crate) struct Picture {
    pub(crate) pixels: Pixels,
    /// What comes in its place, to be put into the element that shows it.
    pub(crate) coming: Option<El>,
}

/// What Rune calls the text box of `input`.
pub(crate) const fn input_key(input: Input) -> &'static str {
    match input {
        Input::Auth => "input-auth",
        Input::AuthSecondary => "input-auth-secondary",
        Input::AuthCallingCode => "input-auth-calling-code",
        Input::AuthCountrySearch => "input-auth-country-search",
        Input::ChatFilter => "input-chat-filter",
        Input::Composer => "input-composer",
        Input::Overlay => "input-overlay",
    }
}

/// What Rune calls the row of a message.
pub(crate) fn message_key(message_id: i64) -> String {
    format!("message{message_id}")
}

/// A press handler that runs `action`.
pub(crate) fn run(action: Action) -> impl Fn(&mut TelegramApp) + 'static {
    move |app| app.dispatch(action.clone())
}

impl TelegramApp {
    /// The app over the backend that takes `commands` and reports `events`, reading the time
    /// from `clock`; without `families`, Rune picks the fonts.
    pub fn new(
        settings: SharedSettings,
        store: Arc<Store>,
        commands: UnboundedSender<BackendCommand>,
        events: UnboundedReceiver<BackendEvent>,
        families: Option<Families>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        let config = SessionConfig::from(&settings).drawing(Part::ALL, &settings.theme);
        let session = Session::new(store, config, clock);
        Self {
            settings,
            session,
            commands,
            events,
            families,
            families_shown: false,
            // Of nobody until `setup`
            themes: channel().1,
            asked: Asked::default(),
            later: Vec::new(),
            edits: INPUTS.map(|_| TextEdit::new("")),
            waker: None,
            images: None,
            moving: None,
            loaded: HashMap::new(),
            scale: 1.0,
            active: true,
            still: Cell::new(false),
            minithumbnails: Default::default(),
            logo: None,
            background: None,
            background_shown: false,
            decorations: Vec::new(),
            decorations_shown: Vec::new(),
            at_bottom: true,
            at_bottom_later: true,
            rows: 0..0,
            menu_at: [0.0; 4],
            reacts_up: true,
            submenu: None,
            show_secret: false,
            connection_pointed: false,
            typed_in: None,
            turn: Turn::Ahead,
            turned: false,
            noticed: false,
            corner: (0, [false; 3]),
            drag_resize: None,
            window_title: String::new(),
        }
    }

    /// Runs `action` through the session and applies what it asks for.
    pub(crate) fn dispatch(&mut self, action: Action) {
        let Effects {
            commands,
            scroll,
            focus,
            media_evicted,
            quit,
            ..
        } = self.update(action);
        for command in commands {
            let _ = self.commands.send(command);
        }
        self.asked.scroll = scroll.or(self.asked.scroll.take());
        self.asked.focus = focus.or(self.asked.focus);
        self.asked.quit |= quit;
        if media_evicted {
            for cache in &self.minithumbnails {
                cache.borrow_mut().clear();
            }
            self.images = self.waker.clone().map(ImageCache::new);
        }
        for input in INPUTS {
            let text = self.text(input);
            if self.edits[input as usize].text != text {
                let text = text.to_owned();
                let edit = self.edit(input);
                let caret = caret_after(&edit.text, edit.focus, &text);
                edit.replace_text(text);
                (edit.anchor, edit.focus) = (caret, caret);
            }
        }
    }

    /// Runs `action` through the session, and sees which page of signing in follows which.
    fn update(&mut self, action: Action) -> Effects {
        let goes_back = matches!(action, Action::AuthBack);
        let before = self.session.auth.step();
        let effects = self.session.update(action);
        let after = self.session.auth.step();
        let sliding = self.settings.theme.motion.pages == Pages::Slide;
        let has_cover = self.settings.theme.sign_in.cover;
        let way = turn::Turn::between(before, after, goes_back, has_cover);
        if let Some(way) = way.filter(|_| sliding) {
            self.turn = match way {
                turn::Turn::Ahead => Turn::Ahead,
                turn::Turn::Back => Turn::Back,
                turn::Turn::Uncover => Turn::Uncover,
                turn::Turn::Cover => Turn::Cover,
            };
            self.turned = true;
        }
        effects
    }

    /// Runs `actions` in the next [`poll`].
    pub(crate) fn dispatch_later(&mut self, actions: impl IntoIterator<Item = Action>) {
        let before = self.later.len();
        self.later.extend(actions);
        if self.later.len() > before {
            self.wake();
        }
    }

    /// The end of the messages is in view or out of it, which shows from the next [`poll`] on:
    /// what changes while Rune scrolls can't be seen to slide.
    pub(crate) fn is_at_bottom_later(&mut self, at_bottom: bool) {
        self.at_bottom_later = at_bottom;
        self.wake();
    }

    /// Has Rune call [`poll`].
    fn wake(&self) {
        if let Some(wake) = &self.waker {
            wake();
        }
    }

    /// What the session holds for the text box of `input`.
    fn text(&self, input: Input) -> &str {
        let session = &self.session;
        match input {
            Input::Auth => &session.auth.input,
            Input::AuthSecondary => &session.auth.secondary,
            Input::AuthCallingCode => &session.auth.calling_code,
            Input::AuthCountrySearch => &session.auth.country_query,
            Input::ChatFilter => &session.sidebar.filter,
            Input::Composer => &session.composer.text,
            Input::Overlay => session.overlay.input().unwrap_or_default(),
        }
    }

    /// The editor of the text box of `input`.
    pub(crate) fn edit(&mut self, input: Input) -> &mut TextEdit {
        &mut self.edits[input as usize]
    }

    /// The same, only to look at.
    pub(crate) fn edit_of(&self, input: Input) -> &TextEdit {
        &self.edits[input as usize]
    }

    /// The text box of `input` in one line. Typing in it and `Enter` are the session's to
    /// handle.
    pub(crate) fn text_box(&self, input: Input, placeholder: &str, look: Look) -> El {
        let edit = self.edit_of(input);
        let field = self.bind(input, text_box(edit, placeholder, look));
        if !look.is_underlined() {
            return field;
        }
        let field = self.followed(input, field);
        let active = self.typed_in == Some(input);
        // Beside the text it is a field as well
        underlined(field, placeholder, look, edit.text.is_empty(), active).on_background_press(
            move |_: &mut Self, tx: &mut Tx| tx.focus_when_shown(input_key(input), false),
        )
    }

    /// The text box of `input`, which tells in `typed_in` whether it is that.
    pub(crate) fn followed(&self, input: Input, field: El) -> El {
        field.on_focus_change(move |app: &mut Self, focused, _: &mut Tx| {
            if focused {
                app.typed_in = Some(input);
            } else if app.typed_in == Some(input) {
                app.typed_in = None;
            }
        })
    }

    /// The box a message is written in.
    pub(crate) fn message_box(&self, placeholder: &str) -> El {
        let edit = self.edit_of(Input::Composer);
        self.bind(Input::Composer, composer(edit, placeholder))
    }

    fn bind(&self, input: Input, field: El) -> El {
        type Typed = fn(String) -> Action;
        let (typed, enter): (Typed, Option<Action>) = match input {
            Input::Auth => (Action::SetAuthInput, Some(Action::SubmitAuth)),
            Input::AuthSecondary => (Action::SetAuthSecondary, Some(Action::SubmitAuth)),
            Input::AuthCallingCode => (Action::SetAuthCallingCode, Some(Action::SubmitAuth)),
            Input::AuthCountrySearch => (
                Action::SetAuthCountryQuery,
                Some(Action::PickFoundAuthCountry),
            ),
            Input::ChatFilter => (Action::SetChatFilter, None),
            Input::Overlay => (Action::SetOverlayInput, Some(Action::SubmitOverlay)),
            Input::Composer => (Action::SetComposerText, Some(Action::SendComposer)),
        };
        field
            .key(input_key(input))
            .on_edit(move |app: &mut Self| app.edit(input))
            .on_input_change(move |app: &mut Self, _: &mut Tx| {
                let text = app.edit(input).text.clone();
                app.dispatch(typed(text));
            })
            .on_submit(move |app: &mut Self, _: &mut Tx| {
                if input == Input::Composer && app.session.send_with_ctrl_enter() {
                    return;
                }
                if let Some(action) = enter.clone() {
                    app.dispatch(action);
                }
            })
    }

    /// The picture in the file at `path`, to be shown `size` wide.
    pub(crate) fn picture(&self, path: &Path, size: f32) -> Option<Image> {
        // Twice the pixels, for windows on displays that are scaled
        Some(self.images.as_ref()?.file(path, size, 2.0))
    }

    /// What `still`, a picture in a box of this `size`, is seen as: the sticker or GIF at
    /// `moving`, with `pixels` of its own, takes its place once it has a frame. Nothing if there
    /// is neither.
    pub(crate) fn moving(
        &self,
        still: Option<Pixels>,
        moving: Option<&Path>,
        pixels: (i32, i32),
        size: (f32, f32),
        covers: bool,
        spot: Spot,
    ) -> Option<Picture> {
        let moving = moving.zip(self.moving.as_ref()).map(|(path, all)| {
            let size = frame_size(pixels, size, covers, self.scale);
            all.play(path, size, spot)
        });
        Some(match (moving, still) {
            (Some((pixels, false)), Some(still)) => Picture {
                pixels: still,
                coming: Some(unseen(&pixels)),
            },
            (Some((pixels, _)), _) | (None, Some(pixels)) => Picture {
                pixels,
                coming: None,
            },
            (None, None) => return None,
        })
    }

    /// Lets what moves stand still where nobody looks at it, and stops what isn't drawn any
    /// more; whether the window has to be drawn anew.
    fn see_what_moves(&mut self, tx: &mut Tx) -> bool {
        let scaled = self.scale != tx.scale();
        self.scale = tx.scale();
        let Some(moving) = &self.moving else {
            return scaled;
        };
        let still = !self.active || self.still.get();
        moving.pause(still || self.session.is_chat_covered(), still);
        moving.tidy();
        if moving.any() {
            tx.wake_after_key(TIDY, TIDY_EVERY);
        }
        moving.began() || scaled
    }

    /// Tells the rings of files that are loaded how much of them is there now.
    fn see_what_loads(&mut self) {
        let loaded = self.session.loaded();
        self.loaded.retain(|id, _| loaded.contains_key(id));
        for (id, part) in loaded {
            let ring = self.loaded.entry(id);
            ring.or_insert_with(|| Live::new(part)).set(part);
        }
    }

    /// How much of `media` in the message `id` is there, while it is loaded.
    pub(crate) fn loaded(&self, id: i64, media: &MediaVm) -> Option<&Live<f32>> {
        media.loading.and_then(|_| self.loaded.get(&id))
    }

    /// The picture in these bytes.
    pub(crate) fn image(&self, bytes: impl Into<Arc<[u8]>>) -> Option<Image> {
        Some(self.images.as_ref()?.load(bytes))
    }

    /// `qr` as a picture on a white plate, as the theme's `[qr]` has it; without one, the plate
    /// waits for it.
    pub(crate) fn qr_code(&self, qr: Option<&Qr>) -> El {
        /// Modules of a code to sign in with, side by side.
        const MODULES: usize = 41;
        /// Width of what is inside the ring where codes have no mark.
        const INSIDE: f32 = 44.0;

        let picture = qr.and_then(|qr| self.image(Arc::clone(qr.bmp())));
        let of = self.settings.theme.qr.plate(qr.map_or(MODULES, Qr::width));
        let plate = Plate {
            picture: of.picture,
            padding: of.padding,
            radius: of.radius,
        };
        let own = |size| disc(Icon::Mark.path(), size);
        let mark = of
            .mark
            .map(|size| self.logo(size).unwrap_or_else(|| own(size)));
        if qr.is_none() {
            let size = of.mark.unwrap_or(INSIDE);
            let waits = spinner_around(mark, size, NightPalette::qr_mark());
            return qr_code(None, plate, Some(waits)).label(t!("gui-qr-code-waits"));
        }
        qr_code(picture.as_ref().map(Image::pixels), plate, mark).label(t!("gui-qr-code"))
    }

    /// The theme's picture instead of tgrs's mark, if it has one.
    pub(crate) fn logo(&self, size: f32) -> Option<El> {
        let logo = self.logo.as_ref()?;
        Some(contain(logo.pixels(), size, size, 0.0))
    }

    /// The tiny picture that came with a message (decoded once and cached).
    pub(crate) fn minithumbnail(&self, base64: &str) -> Option<Image> {
        self.image(self.minithumbnail_file(base64, false)?)
    }

    /// The same as it stands for the picture of a message.
    pub(crate) fn preview(&self, base64: &str) -> Option<Image> {
        let blurred = self.settings.theme.chat.previews == Previews::Blurred;
        self.image(self.minithumbnail_file(base64, blurred)?)
    }

    /// Its file: messages of two chats can have the same number, so it is known by what it is.
    fn minithumbnail_file(&self, base64: &str, blurred: bool) -> Option<Arc<[u8]>> {
        let mut cache = self.minithumbnails[usize::from(blurred)].borrow_mut();
        if let Some(file) = cache.get(base64) {
            return Some(Arc::clone(file));
        }
        let file = if blurred {
            preview::enlarged(base64, true)?
        } else {
            decode_base64(base64)?
        };
        let file: Arc<[u8]> = file.into();
        if cache.len() >= MINITHUMBNAILS {
            cache.clear();
        }
        cache.insert(base64.to_owned(), Arc::clone(&file));
        Some(file)
    }

    /// Opens the menu of a chat or a message at a place in the window.
    pub(crate) fn open_menu(&mut self, menu: Menu, at: [f32; 4]) {
        self.menu_at = at;
        self.submenu = None;
        self.dispatch(Action::OpenMenu(menu));
    }

    /// Draws with `theme` from now on.
    fn follow_theme(&mut self, theme: Theme) {
        if let Some(families) = &mut self.families
            && !self.settings.theme.fonts.same_files(&theme.fonts)
        {
            *families = Families::new(&theme, families);
            self.families_shown = false;
        }
        design::install(&theme, self.families.as_ref());
        if self.settings.theme.sounds != theme.sounds {
            let _ = self
                .commands
                .send(BackendCommand::SetThemeSounds(theme.sounds.clone()));
        }
        self.settings.theme = theme;
        self.load_background();
        self.load_logo();
        self.load_decorations();
    }

    /// Reads the theme's picture behind the messages, again if it was read before: another
    /// one may be in the same file.
    fn load_background(&mut self) {
        let before = self.background.take();
        let (Some(images), Some(path)) = (&self.images, &self.settings.theme.background.image)
        else {
            return;
        };
        if let Some(before) = before {
            images.evict(before.id());
        }
        // Only a drawing is made to a size
        self.background = Some(images.file(path, BACKGROUND, 1.0));
        self.background_shown = false;
    }

    /// Reads the theme's logo, again if it was read before.
    fn load_logo(&mut self) {
        let before = self.logo.take();
        let (Some(images), Some(path)) = (&self.images, &self.settings.theme.logo) else {
            return;
        };
        if let Some(before) = before {
            images.evict(before.id());
        }
        self.logo = Some(images.file(path, LOGO, 2.0));
    }

    /// Reads the theme's `[[decorations]]` images, evicting any previous ones.
    fn load_decorations(&mut self) {
        let before = std::mem::take(&mut self.decorations);
        self.decorations_shown.clear();
        let Some(images) = &self.images else {
            return;
        };
        for image in before.into_iter().flatten() {
            images.evict(image.id());
        }
        let entries = &self.settings.theme.decorations;
        self.decorations = entries
            .iter()
            .map(|dec| {
                // `.tgs` / `.webm` / `.mp4` are decoded solely by `tgrs_app::player`
                let ext = dec
                    .image
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_ascii_lowercase);
                let player_only = matches!(ext.as_deref(), Some("tgs" | "webm" | "mp4"));
                (!player_only).then(|| images.file(&dec.image, BACKGROUND, 1.0))
            })
            .collect();
        self.decorations_shown = vec![false; entries.len()];
    }

    /// Click-through `[[decorations]]` for `(target, layer)`, wrapped in one keyed inert layer
    /// so dynamic overlays never shift sibling indices in the parent container.
    pub(crate) fn decorations(
        &self,
        target: tgrs_app::theme::decorations::Target,
        layer: tgrs_app::theme::decorations::Layer,
    ) -> Option<El> {
        use tgrs_app::{
            player::Spot,
            theme::{
                self,
                decorations::{Anchor as ThemeAnchor, Target as ThemeTarget},
            },
        };
        use tgrs_rune_ui::atoms::picture::{Anchor, Fit, decoration, unseen};

        let mut out = Vec::new();
        for (idx, dec) in self.settings.theme.decorations.iter().enumerate() {
            if dec.target != target || dec.layer != layer {
                continue;
            }
            let anchor = match dec.anchor {
                ThemeAnchor::TopLeft => Anchor::TopLeft,
                ThemeAnchor::TopRight => Anchor::TopRight,
                ThemeAnchor::BottomLeft => Anchor::BottomLeft,
                ThemeAnchor::BottomRight => Anchor::BottomRight,
                ThemeAnchor::Center => Anchor::Center,
                ThemeAnchor::Fill => Anchor::Fill,
            };
            let fit = match dec.fit {
                theme::Fit::Cover => Fit::Cover,
                theme::Fit::Contain => Fit::Contain,
                theme::Fit::Stretch => Fit::Stretch,
                theme::Fit::Tile => Fit::Tile,
                theme::Fit::Center => Fit::Center,
            };
            let still = self.decorations.get(idx).and_then(Option::as_ref);
            let natural = still
                .and_then(Image::size)
                .map(|[w, h]| [w as f32, h as f32]);
            let key = format!("decoration-{target:?}-{layer:?}-{idx}");

            let mut pending_pixels = None;
            if dec.animated
                && let Some(moving) = &self.moving
            {
                let [pw, ph] = dec.size.or(natural).unwrap_or([256.0, 256.0]);
                let play_size = (
                    (pw * self.scale).ceil().max(1.0) as u32,
                    (ph * self.scale).ceil().max(1.0) as u32,
                );
                let spot = match target {
                    ThemeTarget::Chat => Spot::Chat,
                    ThemeTarget::Chats | ThemeTarget::Folders | ThemeTarget::Window => Spot::Panel,
                };
                let (pixels, began) = moving.play(&dec.image, play_size, spot);
                if began {
                    let size = dec.size.or(natural).or(Some([pw, ph]));
                    out.push(
                        decoration(
                            &pixels,
                            size,
                            anchor,
                            fit,
                            dec.size,
                            dec.offset,
                            dec.opacity,
                        )
                        .key(key),
                    );
                    continue;
                }
                pending_pixels = Some(pixels);
            }

            // Emit at most one keyed element per decoration so node counts never shift when frame 0 arrives.
            if let Some(image) = still
                && let Some(size) = natural
            {
                let shown = decoration(
                    image.pixels(),
                    Some(size),
                    anchor,
                    fit,
                    dec.size,
                    dec.offset,
                    dec.opacity,
                );
                out.push(shown.children(pending_pixels.as_ref().map(unseen)).key(key));
            } else if let Some(pixels) = pending_pixels {
                out.push(unseen(&pixels).inert().key(key));
            }
        }
        if out.is_empty() {
            return None;
        }
        Some(
            el().key(format!("decorations-{target:?}-{layer:?}"))
                .pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .inert()
                .children(out),
        )
    }

    /// Loads more when what is in view is near an end of the loaded messages.
    fn rows_shown(&mut self) {
        let rows = self.rows.clone();
        let more: Vec<Action> = rows.filter_map(|row| self.session.row_shown(row)).collect();
        self.dispatch_later(more);
    }

    /// The rows of the timeline in view are now `rows`.
    pub(crate) fn see_rows(&mut self, rows: Range<usize>) {
        self.rows = rows;
        self.rows_shown();
    }

    /// Persistent banner shown while connecting, reconnecting, or catching up on updates.
    fn connection_banner(&self) -> Option<El> {
        let text = self.session.connection_banner()?;
        Some(
            row()
                .key("connection-banner")
                .w_full()
                .px(12.0)
                .py(5.0)
                .justify_center()
                .fill(NightPalette::surface_elevated())
                .border_sides([0.0, 0.0, 1.0, 0.0], NightPalette::border())
                .child(line(text, Size::small(), NightPalette::accent_text())),
        )
    }

    /// The same in the corner, as Telegram Desktop has it: only waiting for a network is told
    /// in words, unless they point at it.
    fn connection_corner(&self) -> Option<El> {
        /// From the edges of the window.
        const SPACE: f32 = 7.0;

        let text = self.session.connection_banner()?;
        let waits = self.session.connection_state == ConnectionState::WaitingForNetwork;
        let disc = waiting((waits || self.connection_pointed).then_some(text));
        let point = |app: &mut Self, over, _: &mut Tx| app.connection_pointed = over;
        Some(
            disc.key("connection-corner")
                .label(text)
                .on_hover_change(point)
                .pin(Some(SPACE), None, None, Some(SPACE)),
        )
    }

    /// What tgrs is doing, or what went wrong.
    fn status_bar(&self) -> Option<El> {
        let panels = &self.settings.theme.panels;
        let status = self.session.status_shown(panels)?;
        let place = panels.get(Panel::Status);
        let color = if status.is_error {
            NightPalette::danger()
        } else {
            NightPalette::text_secondary()
        };
        let bar = across(place.size, place.side).key("status").px(12.0);
        Some(bar.child(line(&status.text, Size::small(), color)))
    }

    /// The floating notice, and where it is in a window that wide.
    fn status_toast(&self, window_width: f32) -> Option<(ToastAt, El)> {
        let panels = &self.settings.theme.panels;
        let (at, status) = self.session.status_toast(panels, window_width)?;
        let words = notice(&status.text, status.is_error);
        let (top, bottom) = if at == ToastAt::Middle {
            (Some(0.0), 0.0)
        } else {
            (None, 18.0)
        };
        // What is behind it can still be pressed
        let toast = row()
            .inert()
            .pin(Some(0.0), top, Some(0.0), Some(bottom))
            .px(13.0)
            .center()
            .child(words.key("status-toast"));
        Some((at, toast))
    }

    /// The key of row `row` of the timeline, which stays with what it shows.
    pub(crate) fn row_key(&self, row: usize) -> String {
        let timeline = &self.session.timeline;
        match timeline.rows.get(row) {
            Some(TimelineRow::Message { msg_index, .. }) => {
                message_key(timeline.messages[*msg_index].id())
            }
            Some(TimelineRow::DateDivider(day)) => format!("day {day}"),
            Some(TimelineRow::Sponsored(idx)) => format!(
                "sponsored {}",
                timeline.sponsored.get(*idx).map_or(0, |m| m.message_id)
            ),
            Some(TimelineRow::UnreadDivider(_)) | None => "unread".to_owned(),
        }
    }
}

/// Lets the backend's events and the theme's changes wake the window.
pub(crate) fn setup(app: &mut TelegramApp, waker: Waker) {
    app.images = Some(ImageCache::new(Arc::clone(&waker)));
    app.moving = Some(Pictures::new(Arc::clone(&waker)));
    app.load_background();
    app.load_logo();
    app.load_decorations();
    app.waker = Some(Arc::clone(&waker));
    let (sender, themes) = channel();
    app.themes = themes;
    let watch = Watch::new(
        app.settings.theme_file.clone(),
        app.settings.dirs.home.clone(),
    );
    let wake = Arc::clone(&waker);
    let started = watch.start(move |change| {
        let running = sender.send(change).is_ok();
        wake();
        running
    });
    let (sender, received) = unbounded_channel();
    let mut events = std::mem::replace(&mut app.events, received);
    let forward = move || {
        while let Some(event) = events.blocking_recv() {
            if sender.send(event).is_err() {
                break;
            }
            waker();
        }
    };
    let thread = std::thread::Builder::new().name("tgrs-events".into());
    if let Err(e) = started.and(thread.spawn(forward)) {
        eprintln!("tgrs-rune: {e}");
    }
}

impl TelegramApp {
    /// Another button has come over the messages of the open chat since the last look, or one
    /// has gone, and that is to be seen.
    fn corner_slides(&mut self) -> bool {
        let shown = self.session.corner_vm(self.at_bottom).shown();
        let now = (self.session.open_chat_id(), shown);
        let (chat, before) = std::mem::replace(&mut self.corner, now);
        let slides = self.settings.theme.motion.chat == Chat::Slide;
        slides && chat == now.0 && before != shown
    }
}

/// Lets what the backend reported happen, and does what the session asked of the window:
/// Rune calls it at the start of a frame and after every handler.
pub(crate) fn poll(app: &mut TelegramApp, _: f64, tx: &mut Tx) -> bool {
    let mut changed = false;
    while let Ok(change) = app.themes.try_recv() {
        app.session.tell_theme(&change);
        if let Change::Theme(theme, _) = change {
            app.follow_theme(*theme);
        }
        changed = true;
    }
    if !std::mem::replace(&mut app.families_shown, true)
        && let Some(families) = &app.families
    {
        families.show(tx);
        changed = true;
    }
    while let Ok(event) = app.events.try_recv() {
        app.dispatch(Action::Backend(event));
        changed = true;
    }
    if changed {
        app.rows_shown();
    }
    // How big it is, is known only now
    let decoded = app.background.as_ref().is_some_and(|b| b.size().is_some());
    if decoded && !std::mem::replace(&mut app.background_shown, true) {
        changed = true;
    }
    for (image, shown) in app.decorations.iter().zip(&mut app.decorations_shown) {
        if image.as_ref().is_some_and(|img| img.size().is_some()) && !std::mem::replace(shown, true)
        {
            changed = true;
        }
    }
    for action in std::mem::take(&mut app.later) {
        app.dispatch(action);
        changed = true;
    }
    changed |= app.at_bottom != app.at_bottom_later;
    app.at_bottom = app.at_bottom_later;

    if app.session.next_change() == Some(Duration::ZERO) {
        app.dispatch(Action::TimePassed);
        changed = true;
    }
    if let Some(time) = app.session.next_change() {
        tx.wake_after_key(TIME, time);
    }

    changed |= app.see_what_moves(tx);
    app.see_what_loads();

    let asked = std::mem::take(&mut app.asked);
    if asked.quit {
        tx.quit();
        return true;
    }
    match asked.scroll {
        Some(TimelineScroll::Row(row)) => {
            tx.scroll_center_in_instant(TIMELINE, app.row_key(row));
            changed = true;
        }
        Some(TimelineScroll::Bottom) => {
            tx.scroll_to_bottom_instant(TIMELINE);
            changed = true;
        }
        None => {}
    }
    if let Some(input) = asked.focus {
        tx.focus_when_shown(input_key(input), false);
        changed = true;
    }
    let title = app.session.window_title();
    if app.window_title != title {
        tx.set_title(title.clone());
        app.window_title = title;
    }
    let noticed = app.session.status.is_some();
    let fades = app.settings.theme.motion.notices == Notices::Fade;
    let fades = noticed != std::mem::replace(&mut app.noticed, noticed) && fades;
    let slides = app.corner_slides();
    if std::mem::take(&mut app.turned) || fades || slides {
        // Though nobody may have pressed anything
        tx.animated();
        changed = true;
    } else if changed {
        tx.instant();
    }
    changed
}

/// The bar at the top of the window, if it has a frame by tgrs. Whether it has is up to the
/// desktop, which the theme only asks for it when the window opens.
fn window_bar(app: &TelegramApp, cx: &mut Cx<TelegramApp>) -> Option<El> {
    if cx.chrome_insets().height <= 0.0 || cx.is_full_screen() {
        return None;
    }
    cx.titlebar_height(Size::title_bar());
    let button = |icon: Icon, label: &str| title_button(icon.path(), label, false);
    let minimize = button(Icon::WindowMinimize, t!("window-minimize"))
        .on_press(|_: &mut TelegramApp, tx: &mut Tx| tx.minimize());
    let maximize = if cx.is_maximized() {
        button(Icon::WindowRestore, t!("window-restore"))
    } else {
        button(Icon::WindowMaximize, t!("window-maximize"))
    };
    let maximize = maximize.on_press(|_: &mut TelegramApp, tx: &mut Tx| tx.toggle_maximized());
    let close = title_button(Icon::WindowClose.path(), t!("window-close"), true)
        .on_press(|_: &mut TelegramApp, tx: &mut Tx| tx.close_window());
    Some(title_bar(app.active, [minimize, maximize, close]))
}

/// The window: the bar at its top, if that is tgrs's, and the whole app.
pub(crate) fn view(app: &TelegramApp, cx: &mut Cx<TelegramApp>) -> El {
    let (width, height) = cx.window_size();
    let Some(bar) = window_bar(app, cx) else {
        return content(app, cx, (width, height));
    };
    let room = (width, (height - Size::title_bar()).max(0.0));
    let content = content(app, cx, room).h(room.1).key("window");
    col().w_full().h_full().child(bar).child(content)
}

/// The whole app, in this much space.
fn content(app: &TelegramApp, cx: &mut Cx<TelegramApp>, (width, height): (f32, f32)) -> El {
    // As everywhere else on Linux, and not only Space
    cx.press_on_return();
    app.still.set(cx.is_reduced_motion());
    Motion::keep_still(cx.is_reduced_motion());
    let mut toast = app.status_toast(width);
    let over_messages = toast.take_if(|(at, _)| *at == ToastAt::Messages);
    let main = if app.session.auth.is_ready() {
        let (left, right) = (
            app.beside(Side::Left, width),
            app.beside(Side::Right, width),
        );
        let taken: f32 = left.iter().chain(&right).map(|beside| beside.width).sum();
        // With no space between the panels the lines there are over what is beside them
        let lined = Size::splitter() <= 0.0 && !app.session.is_narrow(width);
        let line = |x| {
            let line = el().w(1.0).h_full().fill(NightPalette::border());
            line.absolute(x, 0.0).inert().key(format!("edge {x}"))
        };
        let ends = |panels: &[Beside]| {
            let ends = panels.iter().scan(0.0, |end, beside| {
                *end += beside.width;
                Some((*end, beside.lined))
            });
            let lined = ends.filter(|(_, lined)| *lined);
            lined.map(|(end, _)| end).collect::<Vec<_>>()
        };
        let mut lines = Vec::new();
        if lined {
            lines.extend(ends(&left).into_iter().map(line));
            lines.extend(ends(&right).into_iter().map(|end| line(width - end - 1.0)));
        }
        let chat = app.session.show_chat_pane(width).then(|| {
            app.chat(
                (width - taken).max(200.0),
                app.session.show_narrow_back(width),
                over_messages.map(|(_, toast)| toast),
            )
            .key("chat-pane")
        });
        let main_row = row()
            .key("main-row")
            .w_full()
            .grow(1.0)
            .min_h(0.0)
            .children(left.into_iter().map(|beside| beside.panel))
            .children(chat)
            .children(right.into_iter().rev().map(|beside| beside.panel))
            .children(lines);
        col()
            .w_full()
            .h_full()
            .children(app.chats_bar(Side::Top))
            .child(main_row)
            .children(app.chats_bar(Side::Bottom))
    } else {
        app.sign_in((width, height))
    };
    let status = app.status_bar();
    let (over, under) = match app.settings.theme.panels.get(Panel::Status).side {
        Side::Top => (status, None),
        _ => (None, status),
    };
    let early = !app.session.auth.is_ready() && app.settings.theme.sign_in.start_at_once;
    let (connection, corner) = if early {
        (None, app.connection_corner())
    } else {
        (app.connection_banner(), None)
    };
    let root = col()
        .w_full()
        .h_full()
        .fill(NightPalette::bg())
        .on_drop_files(|app: &mut TelegramApp, files, _| {
            let files = files.iter().map(|file| file.display().to_string());
            app.dispatch(Action::DropFiles(files.collect()));
        })
        .on_window_focus(|app: &mut TelegramApp, active, _| app.active = active)
        .children(app.decorations(
            tgrs_app::theme::decorations::Target::Window,
            tgrs_app::theme::decorations::Layer::Behind,
        ))
        .children(over)
        .children(connection)
        .child(main.key("main").w_full().grow(1.0).min_h(0.0))
        .children(under);
    root.children(app.decorations(
        tgrs_app::theme::decorations::Target::Window,
        tgrs_app::theme::decorations::Layer::Above,
    ))
    .children(corner)
    .children(app.country_box(height))
    .children(app.main_menu())
    .children(app.modal_overlay(height))
    .children(app.picker())
    .children(app.context_menu())
    .children(app.question())
    .children(toast.map(|(_, toast)| toast))
}

#[cfg(test)]
pub(crate) mod test_support;
#[cfg(test)]
mod tests;
