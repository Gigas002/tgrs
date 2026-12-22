//! `TelegramApp`: the GPUI view over one shared [`Session`]. It turns key bindings, clicks
//! and typed text into [`Action`]s, applies the returned [`Effects`] to its widgets (text
//! boxes, the timeline list, focus) and draws the session's view models. What only GPUI
//! needs stays here: focus, scroll state, the mouse text selection, drag-selecting, the
//! menu's position and decoded images.

use tgrs_core::t;

pub mod helpers;

use std::{collections::HashMap, sync::Arc};

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, Image, ImageFormat, KeyBinding, ListAlignment,
    ListState, Pixels, Point, UniformListScrollHandle, Window, div, prelude::*, px,
};
use tgrs_app::{
    bridge::{BackendCommand, BackendEvent},
    session::{
        Action, Effects, Input, Menu, MessageOp, Session, SessionConfig, SystemClock,
        shortcuts::shortcuts,
        timeline::{TimelineChange, TimelineScroll},
        view_model::decode_base64,
    },
    settings::SharedSettings,
};
use tgrs_gpui_ui::{
    atoms::text_input::{InputEvent, TextInput},
    tokens::NightPalette,
};
use tgrs_tdlib::store::Store;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

/// The shortcut at this place in the session's list was pressed.
#[derive(Clone, PartialEq, Debug, gpui::Action)]
#[action(namespace = tgrs_gpui, no_json)]
struct RunShortcut(usize);

/// Registers the session's keyboard shortcuts.
pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys(
        shortcuts()
            .into_iter()
            .enumerate()
            .map(|(at, (chord, _))| KeyBinding::new(chord, RunShortcut(at), None)),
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
    pub(crate) auth: Entity<TextInput>,
    pub(crate) auth_secondary: Entity<TextInput>,
    pub(crate) chat_filter: Entity<TextInput>,
    pub(crate) composer: Entity<TextInput>,
    pub(crate) overlay: Entity<TextInput>,
}

impl Inputs {
    fn get(&self, input: Input) -> &Entity<TextInput> {
        match input {
            Input::Auth => &self.auth,
            Input::AuthSecondary => &self.auth_secondary,
            Input::ChatFilter => &self.chat_filter,
            Input::Composer => &self.composer,
            Input::Overlay => &self.overlay,
        }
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
    qr: Option<(String, Arc<Image>)>,
    pub(crate) sidebar_scroll: UniformListScrollHandle,
    pub(crate) timeline_list: ListState,
    pub(crate) text_selection: Option<TextSelection>,
    pub(crate) dragging_select: bool,
    pub(crate) drag_anchor: Option<i64>,
    pub(crate) menu_position: Option<Point<Pixels>>,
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
        let input = |cx: &mut Context<Self>| cx.new(|cx| TextInput::new("", cx));
        let inputs = Inputs {
            auth: input(cx),
            auth_secondary: input(cx),
            chat_filter: cx.new(|cx| TextInput::new(t!("gui-search"), cx)),
            composer: input(cx),
            overlay: input(cx),
        };

        cx.subscribe(&inputs.auth, |this, _, ev: &InputEvent, cx| match ev {
            InputEvent::Changed(t) => this.dispatch(Action::SetAuthInput(t.clone()), cx),
            InputEvent::Submitted(_) => this.dispatch(Action::SubmitAuth, cx),
            _ => {}
        })
        .detach();
        cx.subscribe(
            &inputs.auth_secondary,
            |this, _, ev: &InputEvent, cx| match ev {
                InputEvent::Changed(t) => this.dispatch(Action::SetAuthSecondary(t.clone()), cx),
                InputEvent::Submitted(_) => this.dispatch(Action::SubmitAuth, cx),
                _ => {}
            },
        )
        .detach();
        cx.subscribe(&inputs.chat_filter, |this, _, ev: &InputEvent, cx| {
            if let InputEvent::Changed(t) = ev {
                this.dispatch(Action::SetChatFilter(t.clone()), cx);
            }
        })
        .detach();
        cx.subscribe(&inputs.composer, |this, _, ev: &InputEvent, cx| {
            let action = match ev {
                InputEvent::Changed(t) => Action::SetComposerText(t.clone()),
                InputEvent::Submitted(_) => Action::SendComposer,
                InputEvent::UpPressed => Action::EditLastOwn,
                InputEvent::PasteNonText => Action::PasteAttachment,
            };
            this.dispatch(action, cx);
        })
        .detach();
        cx.subscribe(&inputs.overlay, |this, _, ev: &InputEvent, cx| match ev {
            InputEvent::Changed(t) => this.dispatch(Action::SetOverlayInput(t.clone()), cx),
            InputEvent::Submitted(_) => this.dispatch(Action::SubmitOverlay, cx),
            _ => {}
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
            qr: None,
            sidebar_scroll: UniformListScrollHandle::new(),
            timeline_list: ListState::new(0, ListAlignment::Bottom, px(300.)),
            text_selection: None,
            dragging_select: false,
            drag_anchor: None,
            menu_position: None,
            minithumbnails: HashMap::new(),
            window_title: String::new(),
        }
    }

    /// Runs `action` through the session and applies what it asks for.
    pub(crate) fn dispatch(&mut self, action: Action, cx: &mut Context<Self>) {
        let fx = self.session.update(action);
        self.apply(fx, cx);
        cx.notify();
    }

    fn apply(&mut self, fx: Effects, cx: &mut Context<Self>) {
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
        for (input, text) in fx.inputs {
            self.inputs
                .get(input)
                .update(cx, |i, cx| i.set_value(text, cx));
        }
        if let Some(input) = fx.focus {
            self.pending_focus = Some(input);
        }
        if fx.media_evicted {
            self.minithumbnails.clear();
            self.minithumbnails.shrink_to_fit();
        }
        if self.session.menu.is_none() {
            self.menu_position = None;
        }
    }

    /// Opens a chat's or a message's menu at the pointer.
    pub(crate) fn open_menu(
        &mut self,
        menu: Menu,
        position: Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        self.menu_position = Some(position);
        self.dispatch(Action::OpenMenu(menu), cx);
        self.menu_position = Some(position);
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
        if let Some(input) = self.pending_focus.take() {
            let handle = self.inputs.get(input).read(cx).focus_handle(cx);
            window.focus(&handle, cx);
        }
        let title = self.session.window_title();
        if self.window_title != title {
            window.set_window_title(&title);
            self.window_title = title;
        }

        let main_body = if self.session.auth.is_ready() {
            let sidebar = self.render_sidebar(cx);
            let chat = self.render_chat_pane(cx);
            let drawer = self.render_overlay_drawer(cx);
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(sidebar)
                .child(chat)
                .children(drawer)
        } else {
            self.render_auth_screen(cx)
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
