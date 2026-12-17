//! Core `TelegramApp` entity, key bindings, focus, and top-level `Render` dispatch.

pub mod events;
pub mod helpers;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use gpui::{
    App, Context, Entity, FocusHandle, Focusable, Image, KeyBinding, ListAlignment, ListState,
    UniformListScrollHandle, Window, actions, div, prelude::*, px,
};
use tgrs_app::settings::SharedSettings;
use tgrs_core::model::{ChatListEntry, MessageEntry};
use tgrs_tdlib::store::Store;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::state::{
    ActiveOverlay, AuthPrompt, ContextMenu, GuiCommand, GuiEvent, InlineQueryState, StickerPopover,
    TimelineRow,
};
use tgrs_gpui_ui::{
    atoms::text_input::{InputEvent, TextInput},
    tokens::NightPalette,
};

actions!(tgrs_gpui, [DismissPopover]);

/// Registers top-level keybindings (`Escape` to dismiss menus/popovers/selection).
pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", DismissPopover, None)]);
}

/// Official Telegram Desktop `st::msgMaxWidth` (430px).
pub(crate) const MSG_MAX_WIDTH: f32 = 430.0;

/// Main GPUI application entity.
pub struct TelegramApp {
    pub(crate) focus_handle: FocusHandle,
    pub(crate) settings: SharedSettings,
    pub(crate) store: Arc<Store>,
    pub(crate) cmd_tx: UnboundedSender<GuiCommand>,

    // Auth state
    pub(crate) auth: AuthPrompt,
    pub(crate) auth_error: Option<String>,
    pub(crate) qr_image: Option<Arc<Image>>,
    pub(crate) auth_input: Entity<TextInput>,
    pub(crate) auth_input_secondary: Entity<TextInput>,

    // Sidebar state
    pub(crate) search_input: Entity<TextInput>,
    pub(crate) show_archived: bool,
    /// When `Some(chat_id)`, the left sidebar shows that forum's topics list
    /// (just like official Telegram Desktop) with a back button to all chats.
    pub(crate) forum_sidebar_chat_id: Option<i64>,
    pub(crate) cached_chats: Vec<ChatListEntry>,
    pub(crate) sidebar_scroll: UniformListScrollHandle,

    // Timeline state
    pub(crate) cached_messages: Vec<MessageEntry>,
    pub(crate) cached_message_index: HashMap<i64, usize>,
    pub(crate) timeline_rows: Vec<TimelineRow>,
    pub(crate) timeline_list: ListState,
    /// Multi-selected message ids (via drag-select or context menu "Select").
    pub(crate) selected_messages: HashSet<i64>,
    /// True while dragging with left mouse button across message rows.
    pub(crate) dragging_select: bool,
    /// Message id where a drag-select started.
    pub(crate) drag_anchor_msg: Option<i64>,

    // Composer & popovers
    pub(crate) composer_input: Entity<TextInput>,
    pub(crate) reply_to: Option<(i64, String)>,
    pub(crate) editing_message_id: Option<i64>,
    pub(crate) send_silent: bool,
    pub(crate) inline_query: Option<InlineQueryState>,
    pub(crate) sticker_popover: StickerPopover,

    // Floating cursor-anchored context menu & side drawers
    pub(crate) context_menu: Option<ContextMenu>,
    pub(crate) overlay: ActiveOverlay,
    pub(crate) overlay_input: Entity<TextInput>,
    pub(crate) status: Option<(String, bool)>,

    // Downloaded media & instant minithumbnail caches
    pub(crate) downloaded_files: HashMap<i32, PathBuf>,
    pub(crate) requested_files: HashSet<i32>,
    pub(crate) minithumbnails: HashMap<i64, Arc<Image>>,
}

impl Focusable for TelegramApp {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl TelegramApp {
    /// Creates the root GPUI view and starts polling the backend event channel.
    pub fn new(
        settings: SharedSettings,
        store: Arc<Store>,
        cmd_tx: UnboundedSender<GuiCommand>,
        mut ev_rx: UnboundedReceiver<GuiEvent>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let auth_input = cx.new(|cx| TextInput::new("Type here…", cx));
        let auth_input_secondary = cx.new(|cx| TextInput::new("Last name (optional)", cx));
        let search_input = cx.new(|cx| TextInput::new("Search", cx));
        let composer_input = cx.new(|cx| TextInput::new("Write a message...", cx));
        let overlay_input = cx.new(|cx| TextInput::new("Search or @username…", cx));

        cx.subscribe(&search_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Changed(_)) {
                this.refresh_sidebar_cache(cx);
            }
        })
        .detach();

        cx.subscribe(
            &composer_input,
            |this, _, event: &InputEvent, cx| match event {
                InputEvent::Changed(text) => {
                    this.update_inline_query(text, cx);
                }
                InputEvent::Submitted(_) => {
                    this.send_composer_message(cx);
                }
            },
        )
        .detach();

        cx.subscribe(&auth_input, |this, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Submitted(_)) {
                this.submit_auth(cx);
            }
        })
        .detach();

        cx.subscribe(&overlay_input, |this, _, event: &InputEvent, cx| {
            if let InputEvent::Submitted(text) = event {
                match this.overlay {
                    ActiveOverlay::SearchMessages { .. } => {
                        this.send(GuiCommand::SearchMessages(text.clone()));
                    }
                    ActiveOverlay::FindUsername => {
                        this.send(GuiCommand::FindUsername(text.clone()));
                        this.overlay = ActiveOverlay::None;
                        cx.notify();
                    }
                    _ => {}
                }
            }
        })
        .detach();

        // Pump events from the Tokio backend channel into GPUI cleanly at 60fps+.
        cx.spawn_in(window, async move |weak, cx| {
            loop {
                let mut batch = Vec::new();
                while let Ok(ev) = ev_rx.try_recv() {
                    batch.push(ev);
                }
                if !batch.is_empty() {
                    let ok = weak
                        .update(cx, |this, cx| {
                            for ev in batch {
                                this.handle_event(ev, cx);
                            }
                            cx.notify();
                        })
                        .is_ok();
                    if !ok {
                        break;
                    }
                }
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(16))
                    .await;
            }
        })
        .detach();

        Self {
            focus_handle: cx.focus_handle(),
            settings,
            store,
            cmd_tx,
            auth: AuthPrompt::Connecting,
            auth_error: None,
            qr_image: None,
            auth_input,
            auth_input_secondary,
            search_input,
            show_archived: false,
            forum_sidebar_chat_id: None,
            cached_chats: Vec::new(),
            sidebar_scroll: UniformListScrollHandle::new(),
            cached_messages: Vec::new(),
            cached_message_index: HashMap::new(),
            timeline_rows: Vec::new(),
            timeline_list: ListState::new(0, ListAlignment::Bottom, px(300.)),
            selected_messages: HashSet::new(),
            dragging_select: false,
            drag_anchor_msg: None,
            composer_input,
            reply_to: None,
            editing_message_id: None,
            send_silent: false,
            inline_query: None,
            sticker_popover: StickerPopover::default(),
            context_menu: None,
            overlay: ActiveOverlay::None,
            overlay_input,
            status: None,
            downloaded_files: HashMap::new(),
            requested_files: HashSet::new(),
            minithumbnails: HashMap::new(),
        }
    }

    pub(crate) fn send(&self, cmd: GuiCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    pub(crate) fn dismiss_popovers(
        &mut self,
        _: &DismissPopover,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.context_menu.is_some() {
            self.context_menu = None;
        } else if self.sticker_popover.open {
            self.sticker_popover.open = false;
        } else if self.inline_query.is_some() {
            self.inline_query = None;
        } else if !self.selected_messages.is_empty() {
            self.selected_messages.clear();
        } else if !matches!(self.overlay, ActiveOverlay::None) {
            self.overlay = ActiveOverlay::None;
        }
        cx.notify();
    }
}

impl Render for TelegramApp {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let main_body = if self.auth == AuthPrompt::Ready {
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

        div()
            .track_focus(&self.focus_handle(cx))
            .on_action(cx.listener(Self::dismiss_popovers))
            .size_full()
            .flex()
            .flex_col()
            .bg(NightPalette::bg())
            .text_color(NightPalette::text_primary())
            .child(main_body)
            .when_some(self.status.clone(), |root, (msg, is_err)| {
                root.child(
                    div()
                        .px(px(12.))
                        .py(px(4.))
                        .bg(NightPalette::surface())
                        .border_t_1()
                        .border_color(NightPalette::border())
                        .text_xs()
                        .text_color(if is_err {
                            NightPalette::danger()
                        } else {
                            NightPalette::text_secondary()
                        })
                        .child(msg),
                )
            })
            .children(ctx_menu)
    }
}
