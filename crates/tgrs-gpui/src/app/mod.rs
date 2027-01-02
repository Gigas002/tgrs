//! `TelegramApp`: the GPUI view over one shared [`Session`]. It turns key bindings, clicks
//! and typed text into [`Action`]s, applies the returned [`Effects`] to its widgets (text
//! boxes, the timeline list, focus) and draws the session's view models. What only GPUI
//! needs stays here: focus, scroll state, the
//! menu's position and decoded images.

mod moving;

use tgrs_i18n::t;

use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, mpsc::Receiver},
    time::{Duration, Instant},
};

use gpui::{
    AnyElement, App, ClickEvent, Context, Div, Entity, FocusHandle, Focusable, Image, ImageFormat,
    ImageSource, KeyBinding, ListAlignment, ListState, ObjectFit, Pixels, RenderImage, Role,
    Stateful, UniformListScrollHandle, Window, div, img, prelude::*, px,
};
use gpui_component::ActiveTheme;
use gpui_component::input::{InputEvent, InputState, TextareaState};
use tgrs_app::{
    bridge::{BackendCommand, BackendEvent},
    player::{Spot, Stage, frame_size},
    presence::Presence,
    preview,
    qr::Qr,
    session::{
        Action, Effects, Input, Part, Session, SessionConfig, Status, SystemClock,
        auth::caret_after,
        shortcuts::{COMPOSER_KEYS, ComposerKey, also_for_text, apply_composer_format, shortcuts},
        timeline::{TimelineChange, TimelineScroll},
        view_model::{chat::sliding::Sliding, decode_base64, layout::ToastAt},
    },
    settings::SharedSettings,
    theme::{
        Theme,
        chat::Previews,
        motion::Notices,
        panels::{Panel, Side},
        watch::Change,
    },
};
use tgrs_assets::Icon;
use tgrs_client::{ConnectionState, store::Store};
use tgrs_gpui_ui::{
    atoms::{
        notice::{FADE, notice},
        picture,
        qr_code::{Plate, disc, qr_code},
        spinner::{spinner_around, waiting},
        text_box::{Look, composer_state, text_box},
        tint::Tints,
    },
    molecules::{dialog, menu, title_bar::inner_corners},
    tokens::{NightPalette, Size, text_font, text_line},
};
use tokio::sync::{
    Notify,
    mpsc::{UnboundedReceiver, UnboundedSender},
};

use self::moving::Moving;
use crate::{
    design,
    screens::{
        across, auth::turning::Turning, chat::Reacting, context_menu::OpenMenu, question::Asked,
        window::decorations,
    },
};

/// The shortcut at this place in the session's list was pressed.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = tgrs_gpui, no_json)]
struct RunShortcut(usize);

/// Applies a formatting [`ComposerKey`] to the composer's selection.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = tgrs_gpui, no_json)]
pub(crate) struct FormatText(ComposerKey);

/// gpui-component's key context of a text box with the focus.
const TEXT_BOX: Option<&str> = Some("Input");

/// Registers the session's keyboard shortcuts, after gpui-component's: a text box would
/// take some of them for itself.
pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys(app_keys());
}

/// The session's keyboard shortcuts and the menus' keys. Of several for one key, the last one
/// counts that is for where the focus is.
fn app_keys() -> impl Iterator<Item = KeyBinding> {
    let shortcuts = shortcuts()
        .into_iter()
        .enumerate()
        .flat_map(|(at, (chord, _))| {
            let bind = move |context| KeyBinding::new(chord, RunShortcut(at), context);
            let in_text = (!also_for_text(chord) && chord != "ctrl-k").then(|| bind(TEXT_BOX));
            [Some(bind(None)), in_text].into_iter().flatten()
        });
    // Ctrl+K inserts a link where there is text in the composer, and searches elsewhere
    let link = KeyBinding::new("ctrl-k", FormatText(ComposerKey::InsertLink), TEXT_BOX);
    // The composer's other keys are the text box's own, and caught on their way to it
    let format = COMPOSER_KEYS
        .into_iter()
        .filter_map(|(chord, key)| match key {
            ComposerKey::EditLast | ComposerKey::Paste => None,
            other => Some(KeyBinding::new(chord, FormatText(other), TEXT_BOX)),
        });
    let shortcuts = shortcuts.chain([link]).chain(format);
    shortcuts.chain(menu::keys()).chain(dialog::keys())
}

/// What a click on something that does `action` does.
pub(crate) fn run(
    action: Action,
    cx: &Context<TelegramApp>,
) -> impl Fn(&ClickEvent, &mut Window, &mut App) + use<> {
    let app = cx.weak_entity();
    move |_, _, cx| {
        let _ = app.update(cx, |this, cx| this.dispatch(action.clone(), cx));
    }
}

/// Decoded minithumbnails kept before the cache starts over.
const MINITHUMBNAILS: usize = 128;
/// What of `theme.toml` it draws that the session has to know.
const PARTS: &[Part] = &[
    Part::SignIn,
    Part::Qr,
    Part::Dates,
    Part::Initials,
    Part::Statuses,
    Part::Pinned,
    Part::ChatList,
    Part::OwnIcons,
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
/// How often backend events are drained.
const EVENT_POLL: Duration = Duration::from_millis(16);

/// The text boxes, one per session [`Input`].
pub(crate) struct Inputs {
    pub(crate) auth: Entity<InputState>,
    pub(crate) auth_secondary: Entity<InputState>,
    pub(crate) auth_calling_code: Entity<InputState>,
    pub(crate) auth_country_search: Entity<InputState>,
    pub(crate) chat_filter: Entity<InputState>,
    pub(crate) composer: Entity<TextareaState>,
    pub(crate) overlay: Entity<InputState>,
}

impl Inputs {
    /// The box of `input`, unless it has more than one line.
    fn one_line(&self, input: Input) -> Option<&Entity<InputState>> {
        Some(match input {
            Input::Auth => &self.auth,
            Input::AuthCallingCode => &self.auth_calling_code,
            Input::AuthSecondary => &self.auth_secondary,
            Input::AuthCountrySearch => &self.auth_country_search,
            Input::ChatFilter => &self.chat_filter,
            Input::Overlay => &self.overlay,
            Input::Composer => return None,
        })
    }

    fn focus_handle(&self, input: Input, cx: &App) -> FocusHandle {
        match self.one_line(input) {
            Some(state) => state.focus_handle(cx),
            None => self.composer.focus_handle(cx),
        }
    }

    /// Replaces the text of `input` and puts the cursor after it.
    fn set_value(&self, input: Input, text: String, window: &mut Window, cx: &mut App) {
        let Some(state) = self.one_line(input) else {
            return self.composer.update(cx, |state, cx| {
                let end = text.len();
                state.set_value(text, window, cx);
                state.set_selected_range(end..end, cx);
            });
        };
        state.update(cx, |state, cx| state.set_value(text, window, cx));
    }

    fn set_placeholder(&self, input: Input, text: String, window: &mut Window, cx: &mut App) {
        let Some(state) = self.one_line(input) else {
            return self
                .composer
                .update(cx, |state, cx| state.set_placeholder(text, window, cx));
        };
        state.update(cx, |state, cx| state.set_placeholder(text, window, cx));
    }
}

/// The logo of `theme`, if it is a drawing.
fn drawn_logo(theme: &Theme, cx: &App) -> Option<Arc<RenderImage>> {
    /// As wide as it is shown at most, on a screen with two pixels for each logical one.
    const WIDTH: u32 = 208;

    picture::drawing(theme.logo.as_deref()?, WIDTH, cx)
}

/// The GPUI window's root view.
pub struct TelegramApp {
    focus_handle: FocusHandle,
    pub(crate) settings: SharedSettings,
    pub(crate) session: Session,
    cmd_tx: UnboundedSender<BackendCommand>,
    pub(crate) inputs: Inputs,
    pending_focus: Option<Input>,
    pending_texts: Vec<(Input, String)>,
    placeholders: HashMap<Input, String>,
    auth_secret: bool,
    /// The cells of a code have it while it is typed.
    pub(crate) code_focus: FocusHandle,
    /// The cell that the next digit goes to, if there are digits in those before it.
    pub(crate) code_at: usize,
    /// The pointer is over what tells of the connection while somebody signs in.
    connection_pointed: bool,
    ctrl_enter_send: bool,
    qr: Option<(Qr, Arc<Image>)>,
    /// The theme's logo, if it is a drawing.
    logo: Option<Arc<RenderImage>>,
    /// The stickers and GIFs that move.
    moving: Stage<Moving>,
    /// The stickers in selected messages.
    pub(crate) tints: Tints,
    /// How many pixels of the display one of the window is.
    scale: f32,
    pub(crate) sidebar_scroll: UniformListScrollHandle,
    pub(crate) picker_scroll: UniformListScrollHandle,
    pub(crate) inline_scroll: UniformListScrollHandle,
    pub(crate) timeline_list: ListState,
    pub(crate) menu: Option<OpenMenu>,
    /// What is asked in a box over the window.
    pub(crate) asked: Option<Asked>,
    /// Active drag splitter resize `(panel, side, start_x, start_width)`.
    pub(crate) resizing: Option<(Panel, Side, f32, f32)>,
    minithumbnails: [HashMap<String, Arc<Image>>; 2],
    window_title: String,
    /// The floating notice, and where it is.
    notice: Presence<(ToastAt, Status)>,
    /// What is only there at times in the open chat.
    pub(crate) sliding: Sliding,
    /// The button to react to the message under the pointer.
    pub(crate) reactions: Reacting,
    /// The pages of signing in that turn.
    pub(crate) turning: Option<Turning>,
    /// That Windows was told at the start to leave the top of the window to tgrs.
    pub(crate) hides_title: bool,
    /// Whether the bar at the top is held, which moves the window once the pointer moves.
    pub(crate) title_held: bool,
    /// The round corners of the window at the left and the right of its bottom, for the panels
    /// that are there.
    pub(crate) corners: [Pixels; 2],
}

impl Focusable for TelegramApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TelegramApp {
    /// The root view; starts draining the backend's events into the session, and what
    /// `theme.toml` became.
    pub fn new(
        settings: SharedSettings,
        store: Arc<Store>,
        cmd_tx: UnboundedSender<BackendCommand>,
        (mut ev_rx, themes): (UnboundedReceiver<BackendEvent>, Receiver<Change>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let ctrl_enter_send = settings.app.send_with_ctrl_enter;
        let inputs = Inputs {
            auth: cx.new(|cx| InputState::new(window, cx)),
            auth_secondary: cx.new(|cx| InputState::new(window, cx)),
            auth_calling_code: cx.new(|cx| InputState::new(window, cx)),
            auth_country_search: cx.new(|cx| InputState::new(window, cx)),
            chat_filter: cx.new(|cx| InputState::new(window, cx).placeholder(t!("gui-search"))),
            composer: cx.new(|cx| {
                composer_state(TextareaState::new(window, cx)).submit_on_enter(!ctrl_enter_send)
            }),
            overlay: cx.new(|cx| InputState::new(window, cx)),
        };
        type Typed = fn(String) -> Action;
        let boxes: [(_, Typed, Option<Action>); 6] = [
            (&inputs.auth, Action::SetAuthInput, Some(Action::SubmitAuth)),
            (
                &inputs.auth_secondary,
                Action::SetAuthSecondary,
                Some(Action::SubmitAuth),
            ),
            (
                &inputs.auth_calling_code,
                Action::SetAuthCallingCode,
                Some(Action::SubmitAuth),
            ),
            (
                &inputs.auth_country_search,
                Action::SetAuthCountryQuery,
                Some(Action::PickFoundAuthCountry),
            ),
            (&inputs.chat_filter, Action::SetChatFilter, None),
            (
                &inputs.overlay,
                Action::SetOverlayInput,
                Some(Action::SubmitOverlay),
            ),
        ];
        for (state, typed, enter) in boxes {
            cx.subscribe(state, move |this, state, ev: &InputEvent, cx| match ev {
                InputEvent::Change => {
                    let text = state.read(cx).value().to_string();
                    this.dispatch(typed(text), cx);
                }
                InputEvent::PressEnter { .. } => {
                    if let Some(action) = enter.clone() {
                        this.dispatch(action, cx);
                    }
                }
                InputEvent::Focus | InputEvent::Blur => {}
            })
            .detach();
        }
        cx.subscribe(
            &inputs.composer,
            |this, state, ev: &InputEvent, cx| match ev {
                InputEvent::Change => {
                    let text = state.read(cx).value().to_string();
                    this.dispatch(Action::SetComposerText(text), cx);
                }
                InputEvent::PressEnter { secondary, shift } => {
                    let ctrl_enter = this.session.send_with_ctrl_enter();
                    if (ctrl_enter && *secondary) || (!ctrl_enter && !*shift) {
                        this.dispatch(Action::SendComposer, cx);
                    }
                }
                InputEvent::Focus | InputEvent::Blur => {}
            },
        )
        .detach();

        // On the app, not the window's view, which only hears of keys while something in it
        // has the focus
        let weak = cx.weak_entity();
        App::on_action(cx, move |run: &RunShortcut, cx| {
            let _ = weak.update(cx, |this, cx| this.run_shortcut(run, cx));
        });

        cx.spawn_in(window, async move |weak, cx| {
            loop {
                let mut batch = Vec::new();
                while let Ok(ev) = ev_rx.try_recv() {
                    batch.push(Action::Backend(ev));
                }
                let theme = themes.try_recv().ok();
                let due = |this: &Self, _: &App| this.session.next_change() == Some(Duration::ZERO);
                let Ok(due) = weak.read_with(cx, due) else {
                    break;
                };
                if due {
                    batch.push(Action::TimePassed);
                }
                if !batch.is_empty() || theme.is_some() {
                    let alive = weak
                        .update_in(cx, |this, window, cx| {
                            for action in batch {
                                this.dispatch(action, cx);
                            }
                            if let Some(change) = theme {
                                this.follow_theme(change, window, cx);
                            }
                        })
                        .is_ok();
                    if !alive {
                        break;
                    }
                }
                cx.background_executor().timer(EVENT_POLL).await;
            }
        })
        .detach();

        let news = Arc::<Notify>::default();
        let moving = moving::stage(Arc::clone(&news));
        cx.spawn(async move |weak, cx| {
            loop {
                news.notified().await;
                if weak.update(cx, |_, cx| cx.notify()).is_err() {
                    break;
                }
            }
        })
        .detach();

        let logo = drawn_logo(&settings.theme, cx);
        let hides_title = cfg!(windows) && settings.theme.window.is_framed_here();
        let config = SessionConfig::from(&settings).drawing(PARTS, &settings.theme);
        let session = Session::new(store, config, Arc::new(SystemClock));
        Self {
            focus_handle: cx.focus_handle(),
            settings,
            session,
            cmd_tx,
            inputs,
            pending_focus: None,
            pending_texts: Vec::new(),
            placeholders: HashMap::new(),
            auth_secret: false,
            code_focus: cx.focus_handle(),
            code_at: 0,
            connection_pointed: false,
            ctrl_enter_send,
            qr: None,
            logo,
            moving,
            tints: Tints::default(),
            scale: window.scale_factor(),
            sidebar_scroll: UniformListScrollHandle::new(),
            picker_scroll: UniformListScrollHandle::new(),
            inline_scroll: UniformListScrollHandle::new(),
            timeline_list: ListState::new(0, ListAlignment::Bottom, px(300.)),
            menu: None,
            asked: None,
            resizing: None,
            minithumbnails: Default::default(),
            window_title: String::new(),
            notice: Presence::default(),
            sliding: Sliding::default(),
            reactions: Reacting::default(),
            turning: None,
            hides_title,
            title_held: false,
            corners: [px(0.0); 2],
        }
    }

    /// Draws with the theme the file has now.
    fn follow_theme(&mut self, change: Change, window: &mut Window, cx: &mut Context<Self>) {
        self.session.tell_theme(&change);
        if let Change::Theme(theme, _) = change {
            design::install(&theme, cx);
            design::install_rems(&theme, window);
            // Drawn again from the files, which may have changed too
            for path in [&theme.background.image, &theme.logo]
                .into_iter()
                .flatten()
                .chain(theme.decorations.iter().map(|dec| &dec.image))
            {
                picture::forget(path, cx);
            }
            if self.settings.theme.window != theme.window {
                window.request_decorations(decorations(&theme));
            }
            let sounds_changed = self.settings.theme.sounds != theme.sounds;
            self.settings.theme = *theme;
            if sounds_changed {
                let _ = self.cmd_tx.send(BackendCommand::SetThemeSounds(
                    self.settings.theme.sounds.clone(),
                ));
            }
            if let Some(before) = self.logo.take() {
                cx.drop_image(before, Some(window));
            }
            self.logo = drawn_logo(&self.settings.theme, cx);
            self.timeline_list.remeasure();
        }
        cx.notify();
    }

    /// Runs `action` through the session and applies what it asks for.
    pub(crate) fn dispatch(&mut self, action: Action, cx: &mut Context<Self>) {
        let page = self.page_before(&action);
        let fx = self.session.update(action);
        self.turn_page(page, cx);
        let quit = fx.quit;
        self.apply(fx);
        if quit {
            cx.quit();
            return;
        }
        cx.notify();
    }

    fn apply(&mut self, fx: Effects) {
        for cmd in fx.commands {
            let _ = self.cmd_tx.send(cmd);
        }
        if let Some(change) = fx.timeline {
            match change {
                TimelineChange::Reset { len } => {
                    self.timeline_list.reset(len);
                }
                TimelineChange::Spliced { start, old, new } => {
                    self.timeline_list.splice(start..start + old, new);
                }
            }
        }
        match fx.scroll {
            Some(TimelineScroll::Row(row)) => self.timeline_list.scroll_to_reveal_item(row),
            Some(TimelineScroll::Bottom) => {
                if let Some(last) = self.session.timeline.rows.len().checked_sub(1) {
                    self.timeline_list.scroll_to_reveal_item(last);
                }
            }
            None => {}
        }
        self.pending_texts.extend(fx.inputs);
        if let Some(input) = fx.focus {
            self.pending_focus = Some(input);
        }
        if fx.media_evicted {
            self.minithumbnails = Default::default();
        }
        if self.session.menu.is_none() {
            self.menu = None;
        }
    }

    /// The text box of `input`, if it has one line, in which `purpose` says what to type.
    pub(crate) fn text_box(
        &mut self,
        input: Input,
        purpose: &str,
        look: Look,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let placeholder = if look.tells_purpose() { "" } else { purpose };
        self.set_placeholder(input, placeholder, window, cx);
        let state = self.inputs.one_line(input)?;
        Some(text_box(state, purpose.to_owned(), look, window, cx))
    }

    /// Says what `input` is for, when that changed.
    pub(crate) fn set_placeholder(
        &mut self,
        input: Input,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.placeholders.get(&input).is_none_or(|old| old != text) {
            self.placeholders.insert(input, text.to_owned());
            self.inputs
                .set_placeholder(input, text.to_owned(), window, cx);
        }
    }

    /// Formats what is selected in the composer (and handles context-aware `Ctrl+K`).
    pub(crate) fn format_composer(
        &mut self,
        format: &FormatText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if format.0 == ComposerKey::InsertLink {
            let composer_focused = self.inputs.composer.focus_handle(cx).is_focused(window);
            let (empty, no_sel) = {
                let state = self.inputs.composer.read(cx);
                let sel = state.selected_range();
                (state.value().trim().is_empty(), sel.start == sel.end)
            };
            if !composer_focused || (empty && no_sel) {
                self.dispatch(Action::FocusChatFilter, cx);
                return;
            }
        }
        self.inputs.composer.update(cx, |state, cx| {
            if let Some((text, selection)) =
                apply_composer_format(&state.value(), state.selected_range(), format.0)
            {
                state.replace_all(text, window, cx);
                state.set_selected_range(selection, cx);
            }
        });
    }

    /// Hides what is typed on the sign-in screen while it asks for a password.
    pub(crate) fn set_auth_secret(
        &mut self,
        secret: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.auth_secret != secret {
            self.auth_secret = secret;
            self.inputs
                .auth
                .update(cx, |state, cx| state.set_masked(secret, window, cx));
        }
    }

    /// The tiny picture that came with a message, decoded once.
    pub(crate) fn minithumbnail(&mut self, base64: &str) -> Option<Arc<Image>> {
        self.small(base64, false, decode_base64)
    }

    /// The same as it stands for the picture of a message. GPUI mixes the pixels at its edges
    /// with what is beside it in memory, which is seen in one that is drawn much larger than it is.
    pub(crate) fn preview(&mut self, base64: &str) -> Option<Arc<Image>> {
        let blurred = self.settings.theme.chat.previews == Previews::Blurred;
        self.small(base64, true, |base64| preview::enlarged(base64, blurred))
    }

    /// What `read` makes of `base64`, once: a `preview` or not.
    fn small(
        &mut self,
        base64: &str,
        preview: bool,
        read: impl FnOnce(&str) -> Option<Vec<u8>>,
    ) -> Option<Arc<Image>> {
        let cache = &mut self.minithumbnails[usize::from(preview)];
        if let Some(img) = cache.get(base64) {
            return Some(img.clone());
        }
        let bytes = read(base64)?;
        if cache.len() >= MINITHUMBNAILS {
            cache.clear();
        }
        let img = Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes));
        cache.insert(base64.to_owned(), img.clone());
        Some(img)
    }

    /// What `still`, a picture in a box of this `size`, is seen as: the sticker or GIF at
    /// `moving`, with `pixels` of its own, takes its place once it has a frame. Nothing if there
    /// is neither.
    pub(crate) fn moving(
        &self,
        still: Option<ImageSource>,
        moving: Option<&Path>,
        pixels: (i32, i32),
        size: (f32, f32),
        covers: bool,
        spot: Spot,
    ) -> Option<ImageSource> {
        let frame = moving.and_then(|path| {
            let size = frame_size(pixels, size, covers, self.scale);
            self.moving.play(path, size, spot).screen().frame()
        });
        frame.map(Into::into).or(still)
    }

    /// Stops what moved and isn't seen any more, and lets the rest stand still where nobody
    /// looks at it.
    fn see_what_moves(&mut self, window: &Window, cx: &App) {
        self.scale = window.scale_factor();
        self.moving.begin();
        let still = !window.is_window_active() || cx.reduce_motion();
        self.moving
            .pause(still || self.session.is_chat_covered(), still);
    }

    /// `qr` on its plate, or a plate that waits for it. Its picture is made once.
    pub(crate) fn qr_code(&mut self, qr: Option<&Qr>) -> Stateful<Div> {
        /// Modules of a code to sign in with, side by side.
        const MODULES: usize = 41;
        /// Width of what is inside the ring where codes have no mark.
        const INSIDE: f32 = 44.0;

        let picture = qr.map(|qr| match &self.qr {
            Some((of, image)) if of == qr => image.clone(),
            _ => {
                let image = Arc::new(Image::from_bytes(ImageFormat::Bmp, qr.bmp().to_vec()));
                self.qr = Some((qr.clone(), image.clone()));
                image
            }
        });
        let of = self.settings.theme.qr.plate(qr.map_or(MODULES, Qr::width));
        let plate = Plate {
            picture: of.picture,
            padding: of.padding,
            radius: of.radius,
        };
        let own = |size| disc(Icon::Mark.path(), size).into_any_element();
        let mark = of
            .mark
            .map(|size| self.logo(size).unwrap_or_else(|| own(size)));
        let (mark, says) = if picture.is_some() {
            (mark, t!("gui-qr-code"))
        } else {
            let size = of.mark.unwrap_or(INSIDE);
            let waits = spinner_around(mark, size, NightPalette::qr_mark());
            (Some(waits.into_any_element()), t!("gui-qr-code-waits"))
        };
        div()
            .id("qr-code")
            .role(Role::Image)
            .aria_label(says)
            .flex()
            .justify_center()
            .child(qr_code(picture, plate, mark))
    }

    /// The theme's picture instead of tgrs's mark, if it has one.
    pub(crate) fn logo(&self, size: f32) -> Option<AnyElement> {
        let path = self.settings.theme.logo.as_deref()?;
        let logo = self.logo.clone().map_or_else(|| img(path), img);
        let logo = logo.size(px(size)).object_fit(ObjectFit::Contain);
        Some(logo.into_any_element())
    }

    /// Persistent banner shown while connecting, reconnecting, or catching up on updates.
    fn render_connection_banner(&self) -> Option<Div> {
        let text = self.session.connection_banner()?;
        Some(
            div()
                .w_full()
                .px(px(12.))
                .py(px(5.))
                .bg(NightPalette::surface_elevated())
                .border_b_1()
                .border_color(NightPalette::border())
                .flex()
                .justify_center()
                .text_size(Size::small())
                .text_color(NightPalette::accent_text())
                .child(text),
        )
    }

    /// The same in the corner, as Telegram Desktop has it: only waiting for a network is told
    /// in words, unless they point at it.
    fn render_connection_corner(&self, cx: &mut Context<Self>) -> Option<Stateful<Div>> {
        /// From the edges of the window.
        const SPACE: f32 = 7.0;

        let text = self.session.connection_banner()?;
        let waits = self.session.connection_state == ConnectionState::WaitingForNetwork;
        let disc = waiting((waits || self.connection_pointed).then_some(text));
        let place = div().absolute().left(px(SPACE)).bottom(px(SPACE));
        let point = cx.listener(|this, over: &bool, _, cx| {
            this.connection_pointed = *over;
            cx.notify();
        });
        Some(
            place
                .id("connection-corner")
                .role(Role::Status)
                .aria_label(text)
                .on_hover(point)
                .child(disc),
        )
    }

    /// Puts what the session made of what was typed, such as a phone number, into the boxes.
    fn follow_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let auth = &self.session.auth;
        let typed = [
            (&self.inputs.auth, &auth.input),
            (&self.inputs.auth_calling_code, &auth.calling_code),
        ];
        for (state, text) in typed {
            state.update(cx, |state, cx| {
                let before = state.value();
                if before.as_str() == text.as_str() {
                    return;
                }
                let caret = caret_after(&before, state.cursor(), text);
                state.set_value(text.clone(), window, cx);
                state.set_selected_range(caret..caret, cx);
            });
        }
    }

    /// What tgrs is doing, or what went wrong.
    /// Click-through `[[decorations]]` for `(target, layer)`.
    pub(crate) fn render_decorations(
        &self,
        target: tgrs_app::theme::decorations::Target,
        layer: tgrs_app::theme::decorations::Layer,
        scale: f32,
    ) -> Vec<Div> {
        use tgrs_app::theme::{
            self,
            decorations::{Anchor as ThemeAnchor, Target as ThemeTarget},
        };
        use tgrs_gpui_ui::atoms::picture::{Anchor, Fit};

        let mut out = Vec::new();
        for dec in &self.settings.theme.decorations {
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
            if dec.animated {
                let [pw, ph] = dec.size.unwrap_or([256.0, 256.0]);
                let play_size = (
                    (pw * scale).ceil().max(1.0) as u32,
                    (ph * scale).ceil().max(1.0) as u32,
                );
                let spot = match target {
                    ThemeTarget::Chat => Spot::Chat,
                    ThemeTarget::Chats | ThemeTarget::Folders | ThemeTarget::Window => Spot::Panel,
                };
                if let Some(frame) = self
                    .moving
                    .play(&dec.image, play_size, spot)
                    .screen()
                    .frame()
                {
                    out.push(picture::decoration_frame(
                        frame,
                        anchor,
                        fit,
                        dec.size,
                        dec.offset,
                        dec.opacity,
                    ));
                    continue;
                }
                let ext = dec
                    .image
                    .extension()
                    .and_then(|e| e.to_str())
                    .map(str::to_ascii_lowercase);
                if matches!(ext.as_deref(), Some("tgs" | "webm" | "mp4")) {
                    continue;
                }
            }
            out.push(picture::decoration(
                &dec.image,
                anchor,
                fit,
                dec.size,
                dec.offset,
                dec.opacity,
            ));
        }
        out
    }

    fn render_status(&self) -> Option<Div> {
        let panels = &self.settings.theme.panels;
        let status = self.session.status_shown(panels)?;
        let place = panels.get(Panel::Status);
        let bar = across(place.size, place.side)
            .px(px(12.))
            .text_size(Size::small())
            .text_color(if status.is_error {
                NightPalette::danger()
            } else {
                NightPalette::text_secondary()
            });
        let words = div().overflow_hidden().whitespace_nowrap();
        Some(bar.child(words.child(status.text.clone())))
    }

    /// The floating notice comes and goes, in a window that wide.
    fn follow_notice(&mut self, window_width: f32, window: &Window, cx: &App) {
        let theme = &self.settings.theme;
        let notice = self.session.status_toast(&theme.panels, window_width);
        let notice = notice.map(|(there, status)| (there, status.clone()));
        let fades = theme.motion.notices == Notices::Fade && !cx.reduce_motion();
        let takes = if fades { FADE } else { [Duration::ZERO; 2] };
        self.notice.follow(notice, Instant::now(), takes);
        if self.notice.is_moving() {
            window.request_animation_frame();
        }
    }

    /// The floating notice if it is there.
    pub(crate) fn render_status_toast(&self, there: ToastAt) -> Option<gpui::AnyElement> {
        let toast = self.notice.shown();
        let ((_, status), part) = toast.filter(|((at, _), _)| *at == there)?;
        Some(
            gpui::deferred(
                div()
                    .absolute()
                    .bottom(px(18.))
                    .left_0()
                    .right_0()
                    .when(there == ToastAt::Middle, |toast| toast.top_0().bottom_0())
                    .items_center()
                    .flex()
                    .justify_center()
                    .px(px(13.))
                    .child(notice(status.text.clone(), status.is_error).opacity(part)),
            )
            .priority(2)
            .into_any_element(),
        )
    }

    fn run_shortcut(&mut self, run: &RunShortcut, cx: &mut Context<Self>) {
        let (chord, _) = shortcuts()[run.0];
        if let Some(action) = self.session.shortcut(chord) {
            self.dispatch(action, cx);
        }
    }
}

impl Render for TelegramApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for (input, text) in std::mem::take(&mut self.pending_texts) {
            self.inputs.set_value(input, text, window, cx);
        }
        self.follow_typed(window, cx);
        if let Some(input) = self.pending_focus.take() {
            let handle = if input == Input::Auth && self.session.auth.cells().is_some() {
                self.code_focus.clone()
            } else {
                self.inputs.focus_handle(input, cx)
            };
            window.focus(&handle, cx);
        }
        self.follow_question(window, cx);
        let ctrl_enter = self.session.send_with_ctrl_enter();
        if self.ctrl_enter_send != ctrl_enter {
            self.ctrl_enter_send = ctrl_enter;
            self.inputs
                .composer
                .update(cx, |state, cx| state.set_submit_on_enter(!ctrl_enter, cx));
        }
        self.see_what_moves(window, cx);
        let room = self.room(window);
        let viewport_width = f32::from(room.width);
        self.follow_notice(viewport_width, window, cx);
        let title = self.session.window_title();
        if self.window_title != title {
            window.set_window_title(&title);
            self.window_title = title;
        }

        let status = self.render_status();
        let (over, under) = match self.settings.theme.panels.get(Panel::Status).side {
            Side::Top => (status, None),
            _ => (None, status),
        };
        let ready = self.session.auth.is_ready();
        let scale = window.scale_factor();
        let chats_bottom = ready.then(|| self.render_chats_bar(Side::Bottom, scale, cx));
        let chats_bottom = chats_bottom.flatten();
        let corners = inner_corners(window, cx);
        self.corners = if under.is_some() || chats_bottom.is_some() {
            [px(0.0); 2]
        } else {
            [corners.bottom_left, corners.bottom_right]
        };
        let main_body = if ready {
            let left = self.render_beside(Side::Left, viewport_width, window, cx);
            let right = self.render_beside(Side::Right, viewport_width, window, cx);
            // The chat is only at the edges where no panel is
            for (corner, panels) in self.corners.iter_mut().zip([&left, &right]) {
                if !panels.is_empty() {
                    *corner = px(0.0);
                }
            }
            let taken: Pixels = left.iter().chain(&right).map(|beside| beside.width).sum();
            let width = (viewport_width - f32::from(taken)).max(200.0);
            let chat = self
                .session
                .show_chat_pane(viewport_width)
                .then(|| self.render_chat_pane(viewport_width, width, window, cx));
            let mut lines = self.lines_beside(Side::Left, viewport_width, &left);
            lines.extend(self.lines_beside(Side::Right, viewport_width, &right));
            let chats_top = self.render_chats_bar(Side::Top, scale, cx);
            let main_row = div()
                .relative()
                .flex_1()
                .min_h_0()
                .flex()
                .children(left.into_iter().map(|beside| beside.panel))
                .children(chat)
                .children(right.into_iter().rev().map(|beside| beside.panel))
                .children(lines);
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .children(chats_top)
                .child(main_row)
                .children(chats_bottom)
        } else {
            self.render_auth_screen(window, cx)
        };
        let countries = self.country_box(room.height, window, cx);
        let main_menu = self.render_main_menu(corners.bottom_left, cx);
        let modal = self.render_modal_overlay(window, cx);
        let toasts =
            [ToastAt::Window, ToastAt::Middle].map(|there| self.render_status_toast(there));
        let ctx_menu = self.render_context_menu(window, cx);
        let question = self.render_question(cx);
        let early = !self.session.auth.is_ready() && self.settings.theme.sign_in.start_at_once;
        let (connection, corner) = if early {
            (None, self.render_connection_corner(cx))
        } else {
            (self.render_connection_banner(), None)
        };
        let font_family = cx.theme().font_family.clone();

        let title = self.render_title(window, cx);
        let app = div()
            .relative()
            .track_focus(&self.focus_handle(cx))
            .w_full()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .font(text_font(font_family))
            .when(self.session.auth.is_ready(), |window| {
                window.line_height(text_line())
            })
            .bg(NightPalette::bg())
            .rounded_bl(corners.bottom_left)
            .rounded_br(corners.bottom_right)
            .text_color(NightPalette::text_primary())
            .on_mouse_move(cx.listener(|this, event: &gpui::MouseMoveEvent, _, cx| {
                if this.resizing.is_some() && event.pressed_button != Some(gpui::MouseButton::Left)
                {
                    this.resizing = None;
                    return;
                }
                if let Some((panel, side, start_x, start_w)) = this.resizing {
                    let delta = f32::from(event.position.x) - start_x;
                    let width = match side {
                        Side::Left => start_w + delta,
                        Side::Right => start_w - delta,
                        Side::Top | Side::Bottom => start_w,
                    };
                    this.dispatch(Action::ResizePanel { panel, width }, cx);
                }
            }))
            .on_mouse_up(
                gpui::MouseButton::Left,
                cx.listener(|this, _, _, _| {
                    this.resizing = None;
                }),
            )
            .on_drop(cx.listener(|this, external: &gpui::ExternalPaths, _, cx| {
                let paths: Vec<String> = external
                    .paths()
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect();
                this.dispatch(Action::DropFiles(paths), cx);
            }))
            .children(self.render_decorations(
                tgrs_app::theme::decorations::Target::Window,
                tgrs_app::theme::decorations::Layer::Behind,
                scale,
            ))
            .children(over)
            .children(connection)
            .child(main_body)
            .children(under)
            .children(self.render_decorations(
                tgrs_app::theme::decorations::Target::Window,
                tgrs_app::theme::decorations::Layer::Above,
                scale,
            ))
            .children(corner)
            .children(countries)
            .children(main_menu)
            .children(modal)
            .children(toasts.into_iter().flatten())
            .children(ctx_menu)
            .children(question);
        let all = div().size_full().flex().flex_col();
        all.children(title).child(app)
    }
}

#[cfg(test)]
mod tests;
