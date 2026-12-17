//! Core `TelegramApp` entity, key bindings, focus, and top-level `Render` dispatch.

pub mod events;
pub mod helpers;

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use gpui::{
    App, ClipboardItem, Context, Entity, FocusHandle, Focusable, Image, KeyBinding, ListAlignment,
    ListState, UniformListScrollHandle, Window, actions, div, prelude::*, px,
};
use tgrs_app::settings::SharedSettings;
use tgrs_core::model::{
    ChatFolderFilter, ChatKind, ChatListEntry, MessageEntry, ReplyReturnStack, TdMessageSender,
};
use tgrs_tdlib::store::Store;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::state::{
    ActiveOverlay, AuthPrompt, ContextMenu, GuiCommand, GuiEvent, InlineQueryState, StickerPopover,
    TextSelectionState, TimelineRow,
};
use tgrs_gpui_ui::{
    atoms::text_input::{InputEvent, TextInput},
    tokens::NightPalette,
};

actions!(
    tgrs_gpui,
    [
        DismissPopover,
        CopySelection,
        FocusInChatSearch,
        FocusChatSearch,
        PrevChat,
        NextChat,
        PrevFolder,
        NextFolder,
        OpenSavedMessages,
        OpenArchive,
        OpenPinned1,
        OpenPinned2,
        OpenPinned3,
        OpenPinned4,
        OpenPinned5,
        OpenPinned6,
        OpenPinned7,
        OpenPinned8,
        MarkChatRead,
    ]
);

/// Registers top-level `tdesktop`-compatible keybindings.
pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("escape", DismissPopover, None),
        KeyBinding::new("ctrl-c", CopySelection, None),
        KeyBinding::new("ctrl-f", FocusInChatSearch, None),
        KeyBinding::new("ctrl-k", FocusChatSearch, None),
        KeyBinding::new("alt-up", PrevChat, None),
        KeyBinding::new("ctrl-pageup", PrevChat, None),
        KeyBinding::new("alt-down", NextChat, None),
        KeyBinding::new("ctrl-pagedown", NextChat, None),
        KeyBinding::new("ctrl-shift-up", PrevFolder, None),
        KeyBinding::new("ctrl-shift-down", NextFolder, None),
        KeyBinding::new("ctrl-0", OpenSavedMessages, None),
        KeyBinding::new("ctrl-9", OpenArchive, None),
        KeyBinding::new("ctrl-1", OpenPinned1, None),
        KeyBinding::new("ctrl-2", OpenPinned2, None),
        KeyBinding::new("ctrl-3", OpenPinned3, None),
        KeyBinding::new("ctrl-4", OpenPinned4, None),
        KeyBinding::new("ctrl-5", OpenPinned5, None),
        KeyBinding::new("ctrl-6", OpenPinned6, None),
        KeyBinding::new("ctrl-7", OpenPinned7, None),
        KeyBinding::new("ctrl-8", OpenPinned8, None),
        KeyBinding::new("ctrl-r", MarkChatRead, None),
    ]);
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
    pub(crate) active_folder: tgrs_core::model::ChatFolderFilter,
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
    /// Active mouse text selection inside a message bubble.
    pub(crate) text_selection: Option<TextSelectionState>,
    /// Message id highlighted after jumping from a reply quote or search result.
    pub(crate) highlighted_message_id: Option<i64>,
    /// Active pinned message cursor when cycling the `44px` Pinned Message Strip.
    pub(crate) pinned_index: usize,
    /// Stack of message IDs to return to after jumping to replied-to messages (`tdesktop` `_replyReturns`).
    pub(crate) reply_returns: ReplyReturnStack,
    /// Message IDs whose Telegram spoiler entities have been clicked/revealed.
    pub(crate) revealed_spoilers: HashSet<i64>,
    /// Deferred cross-chat jump target `(chat_id, message_id)` resolved once history loads.
    pub(crate) pending_jump: Option<(i64, i64)>,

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
                InputEvent::UpPressed => {
                    this.edit_last_own_message(cx);
                }
                InputEvent::PasteNonText => {
                    this.send(GuiCommand::PasteAttachment);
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
                    ActiveOverlay::GlobalSearch { .. } => {
                        this.send(GuiCommand::SearchGlobalMessages(text.clone()));
                    }
                    ActiveOverlay::FindUsername => {
                        this.send(GuiCommand::FindUsername(text.clone()));
                        this.overlay = ActiveOverlay::None;
                        cx.notify();
                    }
                    ActiveOverlay::EditProfile { field } => {
                        this.submit_profile_edit(field, text.clone(), cx);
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
            active_folder: tgrs_core::model::ChatFolderFilter::All,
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
            text_selection: None,
            highlighted_message_id: None,
            pinned_index: 0,
            reply_returns: ReplyReturnStack::default(),
            revealed_spoilers: HashSet::new(),
            pending_jump: None,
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

    /// Saves a single edited field of the user's own profile via `GuiCommand::SaveProfile`.
    pub(crate) fn submit_profile_edit(
        &mut self,
        field: tgrs_core::model::ProfileField,
        value: String,
        cx: &mut Context<Self>,
    ) {
        use tgrs_core::model::{ProfileChange, ProfileField};
        let me_id = self.store.me();
        let me = self.store.users().get(&me_id).cloned();
        let (cur_first, cur_last) = me
            .as_ref()
            .map(|u| (u.first_name.clone(), u.last_name.clone()))
            .unwrap_or_default();
        let trimmed = value.trim().to_owned();
        let change = match field {
            ProfileField::FirstName => {
                if trimmed.is_empty() {
                    self.status = Some(("First name cannot be empty".to_owned(), true));
                    cx.notify();
                    return;
                }
                ProfileChange::Name {
                    first_name: trimmed,
                    last_name: cur_last,
                }
            }
            ProfileField::LastName => ProfileChange::Name {
                first_name: if cur_first.is_empty() {
                    "User".to_owned()
                } else {
                    cur_first
                },
                last_name: trimmed,
            },
            ProfileField::Bio => ProfileChange::Bio(trimmed),
            ProfileField::Username => {
                ProfileChange::Username(trimmed.trim_start_matches('@').to_owned())
            }
        };
        self.send(GuiCommand::SaveProfile(change));
        self.status = Some((format!("Saved {}", field.label().to_lowercase()), false));
        self.overlay = ActiveOverlay::None;
        cx.notify();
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
        } else if self.text_selection.is_some() {
            self.text_selection = None;
        } else if !self.selected_messages.is_empty() {
            self.selected_messages.clear();
        } else if self.reply_to.is_some() || self.editing_message_id.is_some() {
            self.reply_to = None;
            self.editing_message_id = None;
        } else if !matches!(self.overlay, ActiveOverlay::None) {
            self.overlay = ActiveOverlay::None;
        }
        cx.notify();
    }

    /// Formats and copies either the active inline text selection or all multi-selected messages.
    pub(crate) fn copy_selected_messages(&mut self, cx: &mut Context<Self>) {
        if let Some(sel) = self
            .text_selection
            .as_ref()
            .and_then(|s| s.selected_text().map(str::to_owned))
        {
            cx.write_to_clipboard(ClipboardItem::new_string(sel));
            self.status = Some(("Copied selected text".to_owned(), false));
            cx.notify();
            return;
        }
        if self.selected_messages.is_empty() {
            return;
        }
        let mut selected: Vec<&MessageEntry> = self
            .cached_messages
            .iter()
            .filter(|m| self.selected_messages.contains(&m.id()))
            .collect();
        selected.sort_by_key(|m| m.id());
        let formatted = if selected.len() == 1 {
            selected[0].message_content_to_string()
        } else {
            selected
                .iter()
                .map(|m| {
                    let author = self
                        .store
                        .sender_name(m.sender())
                        .unwrap_or_else(|| "Unknown".to_owned());
                    format!("{author}: {}", m.message_content_to_string())
                })
                .collect::<Vec<_>>()
                .join("\n")
        };
        let count = selected.len();
        cx.write_to_clipboard(ClipboardItem::new_string(formatted));
        self.status = Some((
            if count == 1 {
                "Copied message text".to_owned()
            } else {
                format!("Copied {count} messages")
            },
            false,
        ));
        cx.notify();
    }

    pub(crate) fn copy_selection(
        &mut self,
        _: &CopySelection,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.copy_selected_messages(cx);
    }

    pub(crate) fn open_in_chat_search(
        &mut self,
        _: &FocusInChatSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.auth != AuthPrompt::Ready || self.store.open_chat_id_i64() == 0 {
            return;
        }
        self.overlay_input.update(cx, |i, cx| i.clear(cx));
        self.overlay = ActiveOverlay::SearchMessages {
            results: Vec::new(),
        };
        let fh = self.overlay_input.read(cx).focus_handle(cx);
        window.focus(&fh, cx);
        cx.notify();
    }

    pub(crate) fn focus_sidebar_search(
        &mut self,
        _: &FocusChatSearch,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.auth != AuthPrompt::Ready {
            return;
        }
        let fh = self.search_input.read(cx).focus_handle(cx);
        window.focus(&fh, cx);
        cx.notify();
    }

    /// Starts editing the most recent outgoing text message when pressing `Up` in an empty composer.
    pub(crate) fn edit_last_own_message(&mut self, cx: &mut Context<Self>) {
        let me_id = self.store.me();
        if let Some(msg) = self.cached_messages.iter().rev().find(|m| {
            matches!(m.sender(), TdMessageSender::User(uid) if uid == me_id)
                && !m.message_content_to_string().trim().is_empty()
        }) {
            let mid = msg.id();
            let text = msg.message_content_to_string();
            self.editing_message_id = Some(mid);
            self.reply_to = None;
            self.composer_input
                .update(cx, |inp, cx| inp.set_value(text, cx));
            cx.notify();
        }
    }

    fn step_chat(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.auth != AuthPrompt::Ready || self.cached_chats.is_empty() {
            return;
        }
        let open = self.store.open_chat_id_i64();
        let len = self.cached_chats.len() as isize;
        let next_idx = match self.cached_chats.iter().position(|c| c.chat_id == open) {
            Some(cur) => (cur as isize + delta).clamp(0, len - 1) as usize,
            None => 0,
        };
        if let Some(cid) = self.cached_chats.get(next_idx).map(|c| c.chat_id)
            && cid != open
        {
            self.open_chat(cid, cx);
        }
    }

    fn step_folder(&mut self, delta: isize, cx: &mut Context<Self>) {
        if self.auth != AuthPrompt::Ready {
            return;
        }
        let all = ChatFolderFilter::ALL;
        let cur = all
            .iter()
            .position(|f| *f == self.active_folder)
            .unwrap_or(0) as isize;
        let next = (cur + delta).rem_euclid(all.len() as isize) as usize;
        self.active_folder = all[next];
        self.refresh_sidebar_cache(cx);
    }

    fn open_pinned_slot(&mut self, slot: usize, cx: &mut Context<Self>) {
        if self.auth != AuthPrompt::Ready {
            return;
        }
        let pinned = self
            .store
            .pinned_chat_ids(self.active_folder == ChatFolderFilter::Archived);
        if let Some(&cid) = pinned.get(slot) {
            self.open_chat(cid, cx);
        }
    }

    fn open_saved_messages(
        &mut self,
        _: &OpenSavedMessages,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.auth != AuthPrompt::Ready {
            return;
        }
        let me_id = self.store.me();
        if let Some(cid) = self
            .store
            .chat_list()
            .into_iter()
            .find(|c| c.kind == ChatKind::Saved || c.chat_id == me_id)
            .map(|c| c.chat_id)
        {
            self.open_chat(cid, cx);
        }
    }

    fn open_archive(&mut self, _: &OpenArchive, _: &mut Window, cx: &mut Context<Self>) {
        if self.auth != AuthPrompt::Ready {
            return;
        }
        self.active_folder = if self.active_folder == ChatFolderFilter::Archived {
            ChatFolderFilter::All
        } else {
            ChatFolderFilter::Archived
        };
        self.refresh_sidebar_cache(cx);
    }

    fn mark_open_chat_read(&mut self, _: &MarkChatRead, _: &mut Window, _cx: &mut Context<Self>) {
        let cid = self.store.open_chat_id_i64();
        if cid != 0 {
            self.send(GuiCommand::ToggleRead(cid));
        }
    }

    /// Scrolls the open chat timeline to `target_id` and highlights that row.
    pub(crate) fn jump_to_message(&mut self, target_id: i64, cx: &mut Context<Self>) {
        if let Some(row_idx) = self.timeline_rows.iter().position(|row| match row {
            TimelineRow::Message { msg_index, .. } => self
                .cached_messages
                .get(*msg_index)
                .is_some_and(|m| m.id() == target_id),
            TimelineRow::DateDivider(_) | TimelineRow::UnreadDivider(_) => false,
        }) {
            self.highlighted_message_id = Some(target_id);
            self.timeline_list.scroll_to_reveal_item(row_idx);
            cx.notify();
        } else {
            self.status = Some(("Original message not in loaded history".to_owned(), false));
            cx.notify();
        }
    }

    /// Jumps to `target_id`, recording `from_id` on the reply-return stack (`tdesktop` `_replyReturns`)
    /// so clicking the corner `↓` / `↩` button returns to the originating message.
    pub(crate) fn jump_to_message_from(
        &mut self,
        target_id: i64,
        from_id: Option<i64>,
        cx: &mut Context<Self>,
    ) {
        if let Some(origin) = from_id {
            self.reply_returns.push(origin);
        }
        self.jump_to_message(target_id, cx);
    }

    /// Handles clicking the corner `↓` / `↩` button: pops the reply-return stack unless
    /// `force_bottom` (`Ctrl+Click`) is held or the stack is empty, in which case it jumps
    /// straight to the newest message and clears the stack (matches `tdesktop`).
    pub(crate) fn scroll_down_or_return(&mut self, force_bottom: bool, cx: &mut Context<Self>) {
        if !force_bottom && let Some(return_id) = self.reply_returns.pop() {
            self.jump_to_message(return_id, cx);
            return;
        }
        self.reply_returns.clear();
        self.highlighted_message_id = None;
        if let Some(last_row) = self.timeline_rows.len().checked_sub(1) {
            self.timeline_list.scroll_to_reveal_item(last_row);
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

        let font_family = self.settings.gui.font_family.clone();

        div()
            .track_focus(&self.focus_handle(cx))
            .on_action(cx.listener(Self::dismiss_popovers))
            .on_action(cx.listener(Self::copy_selection))
            .on_action(cx.listener(Self::open_in_chat_search))
            .on_action(cx.listener(Self::focus_sidebar_search))
            .on_action(cx.listener(|this, _: &PrevChat, _, cx| this.step_chat(-1, cx)))
            .on_action(cx.listener(|this, _: &NextChat, _, cx| this.step_chat(1, cx)))
            .on_action(cx.listener(|this, _: &PrevFolder, _, cx| this.step_folder(-1, cx)))
            .on_action(cx.listener(|this, _: &NextFolder, _, cx| this.step_folder(1, cx)))
            .on_action(cx.listener(Self::open_saved_messages))
            .on_action(cx.listener(Self::open_archive))
            .on_action(cx.listener(|this, _: &OpenPinned1, _, cx| this.open_pinned_slot(0, cx)))
            .on_action(cx.listener(|this, _: &OpenPinned2, _, cx| this.open_pinned_slot(1, cx)))
            .on_action(cx.listener(|this, _: &OpenPinned3, _, cx| this.open_pinned_slot(2, cx)))
            .on_action(cx.listener(|this, _: &OpenPinned4, _, cx| this.open_pinned_slot(3, cx)))
            .on_action(cx.listener(|this, _: &OpenPinned5, _, cx| this.open_pinned_slot(4, cx)))
            .on_action(cx.listener(|this, _: &OpenPinned6, _, cx| this.open_pinned_slot(5, cx)))
            .on_action(cx.listener(|this, _: &OpenPinned7, _, cx| this.open_pinned_slot(6, cx)))
            .on_action(cx.listener(|this, _: &OpenPinned8, _, cx| this.open_pinned_slot(7, cx)))
            .on_action(cx.listener(Self::mark_open_chat_read))
            .size_full()
            .flex()
            .flex_col()
            .font_family(font_family)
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
