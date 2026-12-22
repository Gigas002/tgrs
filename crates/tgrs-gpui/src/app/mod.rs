//! `TelegramApp`: the GPUI view over one shared [`Session`]. It turns key bindings, clicks
//! and typed text into [`Action`]s, applies the returned [`Effects`] to its widgets (text
//! boxes, the timeline list, focus) and draws the session's view models. What only GPUI
//! needs stays here: focus, scroll state, the mouse text selection, drag-selecting, the
//! menu's position and decoded images.

use tgrs_core::t;

use std::{collections::HashMap, sync::Arc};

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, Image, ImageFormat, KeyBinding, ListAlignment,
    ListState, Pixels, Point, Subscription, UniformListScrollHandle, Window, div, prelude::*, px,
};
use gpui_component::{
    input::{InputEvent, InputState, TextareaState},
    menu::PopupMenu,
};
use tgrs_app::{
    bridge::{BackendCommand, BackendEvent},
    session::{
        Action, Effects, Input, Menu, MessageOp, Session, SessionConfig, SystemClock,
        shortcuts::{COMPOSER_KEYS, ComposerKey, also_for_text, format_text, shortcuts},
        timeline::{TimelineChange, TimelineScroll},
        view_model::decode_base64,
    },
    settings::SharedSettings,
};
use tgrs_gpui_ui::{atoms::text_box::composer_state, tokens::NightPalette};
use tgrs_tdlib::store::Store;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

/// The shortcut at this place in the session's list was pressed.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = tgrs_gpui, no_json)]
struct RunShortcut(usize);

/// Puts what is selected in the composer between these Markdown marks.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = tgrs_gpui, no_json)]
pub(crate) struct FormatText(&'static str);

/// gpui-component's key context of a text box with the focus.
const TEXT_BOX: Option<&str> = Some("Input");

/// Registers the session's keyboard shortcuts, after gpui-component's: a text box would
/// take some of them for itself.
pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys(
        shortcuts()
            .into_iter()
            .enumerate()
            .flat_map(|(at, (chord, _))| {
                let bind = move |context| KeyBinding::new(chord, RunShortcut(at), context);
                let in_text = (!also_for_text(chord)).then(|| bind(TEXT_BOX));
                [Some(bind(None)), in_text].into_iter().flatten()
            }),
    );
    // The composer's other keys are the text box's own, and caught on their way to it
    cx.bind_keys(
        COMPOSER_KEYS
            .into_iter()
            .filter_map(|(chord, key)| match key {
                ComposerKey::Marks(marks) => {
                    Some(KeyBinding::new(chord, FormatText(marks), TEXT_BOX))
                }
                ComposerKey::EditLast | ComposerKey::Paste => None,
            }),
    );
}

/// Telegram Desktop's `st::msgMaxWidth`.
pub(crate) const MSG_MAX_WIDTH: f32 = 430.0;
/// Decoded minithumbnails kept before the cache starts over.
const MINITHUMBNAILS: usize = 48;
/// How often backend events are drained.
const EVENT_POLL: std::time::Duration = std::time::Duration::from_millis(16);

/// The text boxes, one per session [`Input`].
pub(crate) struct Inputs {
    pub(crate) auth: Entity<InputState>,
    pub(crate) auth_secondary: Entity<InputState>,
    pub(crate) chat_filter: Entity<InputState>,
    pub(crate) composer: Entity<TextareaState>,
    pub(crate) overlay: Entity<InputState>,
}

impl Inputs {
    fn focus_handle(&self, input: Input, cx: &App) -> FocusHandle {
        match input {
            Input::Auth => self.auth.focus_handle(cx),
            Input::AuthSecondary => self.auth_secondary.focus_handle(cx),
            Input::ChatFilter => self.chat_filter.focus_handle(cx),
            Input::Composer => self.composer.focus_handle(cx),
            Input::Overlay => self.overlay.focus_handle(cx),
        }
    }

    /// Replaces the text of `input` and puts the cursor after it.
    fn set_value(&self, input: Input, text: String, window: &mut Window, cx: &mut App) {
        let state = match input {
            Input::Auth => &self.auth,
            Input::AuthSecondary => &self.auth_secondary,
            Input::ChatFilter => &self.chat_filter,
            Input::Overlay => &self.overlay,
            Input::Composer => {
                return self.composer.update(cx, |state, cx| {
                    let end = text.len();
                    state.set_value(text, window, cx);
                    state.set_selected_range(end..end, cx);
                });
            }
        };
        state.update(cx, |state, cx| state.set_value(text, window, cx));
    }

    fn set_placeholder(&self, input: Input, text: String, window: &mut Window, cx: &mut App) {
        let state = match input {
            Input::Auth => &self.auth,
            Input::AuthSecondary => &self.auth_secondary,
            Input::ChatFilter => &self.chat_filter,
            Input::Overlay => &self.overlay,
            Input::Composer => {
                return self
                    .composer
                    .update(cx, |state, cx| state.set_placeholder(text, window, cx));
            }
        };
        state.update(cx, |state, cx| state.set_placeholder(text, window, cx));
    }
}

/// A mouse text selection inside one message.
#[derive(Debug, Clone)]
pub(crate) struct TextSelection {
    /// The message.
    pub(crate) message_id: i64,
    /// Its whole text.
    pub(crate) text: String,
    /// Where the drag started (byte offset).
    pub(crate) anchor: usize,
    /// Where it is now (byte offset).
    pub(crate) cursor: usize,
    /// The mouse button is still down.
    pub(crate) dragging: bool,
}

impl TextSelection {
    /// The selected byte range, ordered.
    pub(crate) fn range(&self) -> std::ops::Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    /// The selected text, when any.
    pub(crate) fn selected_text(&self) -> Option<&str> {
        let r = self.range();
        (r.start < r.end).then(|| self.text.get(r)).flatten()
    }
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
    qr: Option<(String, Arc<Image>)>,
    pub(crate) sidebar_scroll: UniformListScrollHandle,
    pub(crate) timeline_list: ListState,
    pub(crate) text_selection: Option<TextSelection>,
    pub(crate) dragging_select: bool,
    pub(crate) drag_anchor: Option<i64>,
    /// The open menu, where it was opened, and what closes it.
    pub(crate) menu: Option<(Entity<PopupMenu>, Point<Pixels>, Subscription)>,
    minithumbnails: HashMap<i64, Arc<Image>>,
    window_title: String,
}

impl Focusable for TelegramApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TelegramApp {
    /// The root view; starts draining the backend's events into the session.
    pub fn new(
        settings: SharedSettings,
        store: Arc<Store>,
        cmd_tx: UnboundedSender<BackendCommand>,
        mut ev_rx: UnboundedReceiver<BackendEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let inputs = Inputs {
            auth: cx.new(|cx| InputState::new(window, cx)),
            auth_secondary: cx.new(|cx| InputState::new(window, cx)),
            chat_filter: cx.new(|cx| InputState::new(window, cx).placeholder(t!("gui-search"))),
            composer: cx.new(|cx| composer_state(TextareaState::new(window, cx))),
            overlay: cx.new(|cx| InputState::new(window, cx)),
        };
        type Typed = fn(String) -> Action;
        let boxes: [(_, Typed, Option<Action>); 4] = [
            (&inputs.auth, Action::SetAuthInput, Some(Action::SubmitAuth)),
            (
                &inputs.auth_secondary,
                Action::SetAuthSecondary,
                Some(Action::SubmitAuth),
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
        cx.subscribe(&inputs.composer, |this, state, ev: &InputEvent, cx| {
            match ev {
                InputEvent::Change => {
                    let text = state.read(cx).value().to_string();
                    this.dispatch(Action::SetComposerText(text), cx);
                }
                // Shift+Enter has already put a new line in
                InputEvent::PressEnter { shift: false, .. } => {
                    this.dispatch(Action::SendComposer, cx);
                }
                InputEvent::PressEnter { .. } | InputEvent::Focus | InputEvent::Blur => {}
            }
        })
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
                    batch.push(ev);
                }
                if !batch.is_empty() {
                    let alive = weak
                        .update(cx, |this, cx| {
                            for ev in batch {
                                this.dispatch(Action::Backend(ev), cx);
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

        let session = Session::new(store, SessionConfig::from(&settings), Arc::new(SystemClock));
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
            qr: None,
            sidebar_scroll: UniformListScrollHandle::new(),
            timeline_list: ListState::new(0, ListAlignment::Bottom, px(300.)),
            text_selection: None,
            dragging_select: false,
            drag_anchor: None,
            menu: None,
            minithumbnails: HashMap::new(),
            window_title: String::new(),
        }
    }

    /// Runs `action` through the session and applies what it asks for.
    pub(crate) fn dispatch(&mut self, action: Action, cx: &mut Context<Self>) {
        let fx = self.session.update(action);
        self.apply(fx);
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
                    self.minithumbnails.clear();
                    self.text_selection = None;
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
            self.minithumbnails.clear();
            self.minithumbnails.shrink_to_fit();
        }
        if self.session.menu.is_none() {
            self.menu = None;
        }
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

    /// Formats what is selected in the composer.
    pub(crate) fn format_composer(
        &mut self,
        format: &FormatText,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.inputs.composer.update(cx, |state, cx| {
            let (text, selection) = format_text(&state.value(), state.selected_range(), format.0);
            state.replace_all(text, window, cx);
            state.set_selected_range(selection, cx);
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

    /// The mouse selection inside the message whose menu is open.
    pub(crate) fn selected_text_in_menu_message(&self) -> Option<String> {
        let Some(Menu::Message { message_id, .. }) = self.session.menu else {
            return None;
        };
        self.text_selection
            .as_ref()
            .filter(|s| s.message_id == message_id)
            .and_then(TextSelection::selected_text)
            .map(str::to_owned)
    }

    /// Message `message_id`'s minithumbnail, decoded once.
    pub(crate) fn minithumbnail(&mut self, message_id: i64, base64: &str) -> Option<Arc<Image>> {
        if let Some(img) = self.minithumbnails.get(&message_id) {
            return Some(img.clone());
        }
        let bytes = decode_base64(base64)?;
        if self.minithumbnails.len() >= MINITHUMBNAILS {
            self.minithumbnails.clear();
        }
        let img = Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes));
        self.minithumbnails.insert(message_id, img.clone());
        Some(img)
    }

    /// The sign-in QR code's picture, decoded once per link.
    pub(crate) fn qr_image(&mut self, link: &str, png: &[u8]) -> Option<Arc<Image>> {
        if png.is_empty() {
            return None;
        }
        if self.qr.as_ref().is_none_or(|(l, _)| l != link) {
            let img = Arc::new(Image::from_bytes(ImageFormat::Png, png.to_vec()));
            self.qr = Some((link.to_owned(), img));
        }
        self.qr.as_ref().map(|(_, img)| img.clone())
    }

    /// Runs a keyboard shortcut; Escape and copying concern the mouse selection first.
    fn run_shortcut(&mut self, run: &RunShortcut, cx: &mut Context<Self>) {
        let Some((_, action)) = shortcuts().into_iter().nth(run.0) else {
            return;
        };
        match action {
            Action::Dismiss
                if self.session.menu.is_none() && self.text_selection.take().is_some() =>
            {
                cx.notify();
            }
            Action::CopySelected => {
                let selected = self
                    .text_selection
                    .as_ref()
                    .and_then(|s| s.selected_text().map(|t| (s.message_id, t.to_owned())));
                self.dispatch(
                    match selected {
                        Some((id, text)) => Action::Message(MessageOp::CopyText(text), id),
                        None => action,
                    },
                    cx,
                );
            }
            action => self.dispatch(action, cx),
        }
    }
}

impl Render for TelegramApp {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        for (input, text) in std::mem::take(&mut self.pending_texts) {
            self.inputs.set_value(input, text, window, cx);
        }
        if let Some(input) = self.pending_focus.take() {
            let handle = self.inputs.focus_handle(input, cx);
            window.focus(&handle, cx);
        }
        let title = self.session.window_title();
        if self.window_title != title {
            window.set_window_title(&title);
            self.window_title = title;
        }

        let main_body = if self.session.auth.is_ready() {
            let sidebar = self.render_sidebar(cx);
            let chat = self.render_chat_pane(window, cx);
            let drawer = self.render_overlay_drawer(window, cx);
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(sidebar)
                .child(chat)
                .children(drawer)
        } else {
            self.render_auth_screen(window, cx)
        };
        let ctx_menu = self.render_context_menu(cx);
        let font_family = self.settings.gui.font_family.clone();

        div()
            .track_focus(&self.focus_handle(cx))
            .size_full()
            .flex()
            .flex_col()
            .font_family(font_family)
            .bg(NightPalette::bg())
            .text_color(NightPalette::text_primary())
            .child(main_body)
            .when_some(self.session.status.clone(), |root, status| {
                root.child(
                    div()
                        .px(px(12.))
                        .py(px(4.))
                        .bg(NightPalette::surface())
                        .border_t_1()
                        .border_color(NightPalette::border())
                        .text_xs()
                        .text_color(if status.is_error {
                            NightPalette::danger()
                        } else {
                            NightPalette::text_secondary()
                        })
                        .child(status.text),
                )
            })
            .children(ctx_menu)
    }
}
