//! Root GPUI view (`TelegramApp`) implementing Telegram Desktop Night UX:
//! virtualized sidebar, bottom-anchored chat timeline, cursor-positioned
//! right-click context menus, drag multi-select, floating stickers popover,
//! `@` inline bots, and TUI-parity drawers.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use gpui::{
    Anchor, App, Context, Div, Entity, FocusHandle, Focusable, Image, ImageFormat, KeyBinding,
    ListAlignment, ListState, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit,
    SharedString, UniformListScrollHandle, Window, actions, anchored, deferred, div, img, list,
    prelude::*, px, rgb, svg, uniform_list,
};
use tgrs_app::settings::SharedSettings;
use tgrs_core::model::{
    ChatListEntry, InlineResultKind, MediaKind, MessageEntry, NotificationOption,
    NotificationTarget, PrivacyRules, PrivacySetting, SharedMediaFilter, StickerSetEntry,
    TdMessageSender, format_short_timestamp, format_size, parse_inline_bot_query,
};
use tgrs_tdlib::{client::SendAs, store::Store};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::state::{
    ActiveOverlay, AuthAnswer, AuthPrompt, ContextMenu, GuiCommand, GuiEvent, InlineQueryState,
    NOTIFICATION_SCOPES, StickerPopover, TimelineRow,
};
use tgrs_gpui_ui::{
    atoms::{
        avatar::{avatar_color, initials_of},
        text_input::{InputEvent, TextInput},
    },
    tokens::NightPalette,
};

actions!(tgrs_gpui, [DismissPopover]);

/// Registers top-level keybindings (`Escape` to dismiss menus/popovers/selection).
pub fn bind_app_keys(cx: &mut App) {
    cx.bind_keys([KeyBinding::new("escape", DismissPopover, None)]);
}

/// Official Telegram Desktop `st::msgMaxWidth` (430px).
const MSG_MAX_WIDTH: f32 = 430.0;

/// Main GPUI application entity.
pub struct TelegramApp {
    focus_handle: FocusHandle,
    settings: SharedSettings,
    store: Arc<Store>,
    cmd_tx: UnboundedSender<GuiCommand>,

    // Auth state
    auth: AuthPrompt,
    auth_error: Option<String>,
    qr_image: Option<Arc<Image>>,
    auth_input: Entity<TextInput>,
    auth_input_secondary: Entity<TextInput>,

    // Sidebar state
    search_input: Entity<TextInput>,
    show_archived: bool,
    /// When `Some(chat_id)`, the left sidebar shows that forum's topics list
    /// (just like official Telegram Desktop) with a back button to all chats.
    forum_sidebar_chat_id: Option<i64>,
    cached_chats: Vec<ChatListEntry>,
    sidebar_scroll: UniformListScrollHandle,

    // Timeline state
    cached_messages: Vec<MessageEntry>,
    cached_message_index: HashMap<i64, usize>,
    timeline_rows: Vec<TimelineRow>,
    timeline_list: ListState,
    /// Multi-selected message ids (via drag-select or context menu "Select").
    selected_messages: HashSet<i64>,
    /// True while dragging with left mouse button across message rows.
    dragging_select: bool,
    /// Message id where a drag-select started.
    drag_anchor_msg: Option<i64>,

    // Composer & popovers
    composer_input: Entity<TextInput>,
    reply_to: Option<(i64, String)>,
    editing_message_id: Option<i64>,
    send_silent: bool,
    inline_query: Option<InlineQueryState>,
    sticker_popover: StickerPopover,

    // Floating cursor-anchored context menu & side drawers
    context_menu: Option<ContextMenu>,
    overlay: ActiveOverlay,
    overlay_input: Entity<TextInput>,
    status: Option<(String, bool)>,

    // Downloaded media & instant minithumbnail caches
    downloaded_files: HashMap<i32, PathBuf>,
    requested_files: HashSet<i32>,
    minithumbnails: HashMap<i64, Arc<Image>>,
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

    fn send(&self, cmd: GuiCommand) {
        let _ = self.cmd_tx.send(cmd);
    }

    fn dismiss_popovers(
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

    fn submit_auth(&mut self, cx: &mut Context<Self>) {
        let primary = self.auth_input.read(cx).value().trim().to_owned();
        let secondary = self.auth_input_secondary.read(cx).value().trim().to_owned();
        let answer = match self.auth {
            AuthPrompt::Login => AuthAnswer::Phone(primary),
            AuthPrompt::Registration => AuthAnswer::Registration(primary, secondary),
            _ => AuthAnswer::Text(primary),
        };
        self.send(GuiCommand::Auth(answer));
    }

    fn update_inline_query(&mut self, text: &str, cx: &mut Context<Self>) {
        let chat_id = self.store.open_chat_id_i64();
        if chat_id == 0 {
            self.inline_query = None;
            return;
        }
        let Some((bot, query)) = parse_inline_bot_query(text) else {
            if self.inline_query.is_some() {
                self.inline_query = None;
                cx.notify();
            }
            return;
        };
        let unchanged = self
            .inline_query
            .as_ref()
            .is_some_and(|iq| iq.bot_username.eq_ignore_ascii_case(bot) && iq.query == query);
        if unchanged {
            return;
        }
        let bot_username = bot.to_owned();
        let query_owned = query.to_owned();
        let prev_response = self
            .inline_query
            .as_ref()
            .filter(|iq| iq.bot_username.eq_ignore_ascii_case(&bot_username))
            .and_then(|iq| iq.response.clone());
        self.inline_query = Some(InlineQueryState {
            bot_username: bot_username.clone(),
            query: query_owned.clone(),
            loading: true,
            response: prev_response,
            error: None,
        });
        self.send(GuiCommand::QueryInlineBot {
            chat_id,
            bot_username,
            query: query_owned,
            offset: String::new(),
        });
        cx.notify();
    }

    fn send_composer_message(&mut self, cx: &mut Context<Self>) {
        let text = self.composer_input.read(cx).value().trim().to_owned();
        if text.is_empty() {
            return;
        }
        self.composer_input.update(cx, |inp, cx| inp.clear(cx));
        self.inline_query = None;
        let reply_to = self.reply_to.take().map(|(id, _)| id);
        let edit_id = self.editing_message_id.take();
        let silent = self.send_silent;
        self.send(GuiCommand::SendMessage {
            text,
            reply_to,
            edit_id,
            silent,
        });
        cx.notify();
    }

    fn open_chat(&mut self, cid: i64, cx: &mut Context<Self>) {
        let prev = self.store.open_chat_id_i64();
        if prev != 0 && prev != cid {
            let prev_draft = self.composer_input.read(cx).value().to_owned();
            self.send(GuiCommand::SaveDraft {
                chat_id: prev,
                text: prev_draft,
            });
        }
        let draft = self.store.draft(cid, None);
        self.composer_input
            .update(cx, |inp, cx| inp.set_value(draft, cx));
        self.inline_query = None;
        self.reply_to = None;
        self.editing_message_id = None;
        self.selected_messages.clear();
        self.context_menu = None;
        self.sticker_popover.open = false;
        self.forum_sidebar_chat_id = self.store.is_forum(cid).then_some(cid);
        self.timeline_list.reset(0);
        self.send(GuiCommand::OpenChat(cid));
        cx.notify();
    }

    fn open_profile(&mut self, chat_id: i64, cx: &mut Context<Self>) {
        self.overlay = ActiveOverlay::Profile {
            chat_id,
            active_tab: SharedMediaFilter::Photos,
            items: Vec::new(),
            loading: true,
        };
        self.send(GuiCommand::LoadProfile(chat_id));
        self.send(GuiCommand::LoadSharedMedia {
            chat_id,
            filter: SharedMediaFilter::Photos,
            from_message_id: 0,
        });
        cx.notify();
    }

    fn refresh_sidebar_cache(&mut self, cx: &mut Context<Self>) {
        let filter = self
            .search_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        let chats = if self.show_archived {
            self.store.archived_chat_list()
        } else {
            self.store.chat_list()
        };
        self.cached_chats = if filter.is_empty() {
            chats
        } else {
            chats
                .into_iter()
                .filter(|c| c.chat_name.to_ascii_lowercase().contains(&filter))
                .collect()
        };
        // Download small avatar photos for the top chats so the chat list shows real avatars.
        let to_fetch: Vec<(i32, String)> = self
            .cached_chats
            .iter()
            .take(80)
            .filter_map(|c| c.photo.as_ref())
            .filter(|p| {
                !self.downloaded_files.contains_key(&p.id) && !self.requested_files.contains(&p.id)
            })
            .map(|p| (p.id, p.local_path.clone()))
            .collect();
        for (file_id, path) in to_fetch {
            self.requested_files.insert(file_id);
            self.send(GuiCommand::EnsureFileDownloaded { file_id, path });
        }
        cx.notify();
    }

    fn refresh_timeline_cache(&mut self) {
        let prev_row_count = self.timeline_rows.len();
        let prev_first_id = self.cached_messages.first().map(MessageEntry::id);
        let messages = self.store.ordered_messages_snapshot();
        self.cached_message_index.clear();
        self.cached_message_index.reserve(messages.len());
        for (idx, m) in messages.iter().enumerate() {
            self.cached_message_index.insert(m.id(), idx);
        }

        let mut rows = Vec::with_capacity(messages.len() + 8);
        let mut prev_day: Option<String> = None;
        let mut prev_sender: Option<TdMessageSender> = None;
        let mut prev_ts: Option<i32> = None;
        let today = local_day_label(jiff::Timestamp::now().as_second() as i32);

        for (idx, m) in messages.iter().enumerate() {
            let day = local_day_label(m.timestamp());
            let new_day = prev_day.as_deref() != Some(day.as_str());
            if new_day {
                let label = if day == today {
                    "Today".to_owned()
                } else {
                    day.clone()
                };
                rows.push(TimelineRow::DateDivider(label));
                prev_day = Some(day);
            }
            let sender = m.sender();
            let is_grouped = !new_day
                && prev_sender == Some(sender)
                && prev_ts.is_some_and(|t| (m.timestamp() - t).abs() <= 600);
            rows.push(TimelineRow::Message {
                msg_index: idx,
                is_grouped,
            });
            prev_sender = Some(sender);
            prev_ts = Some(m.timestamp());
        }

        let new_row_count = rows.len();
        let new_first_id = messages.first().map(MessageEntry::id);
        self.cached_messages = messages;
        self.timeline_rows = rows;

        // Smart ListState update:
        // - If older messages were prepended at the top, splice `0..0` so scroll NEVER jumps!
        // - If switching chats or resetting from 0, reset and scroll cleanly to the bottom!
        if prev_row_count == 0 || prev_first_id.is_none() {
            self.timeline_list.reset(new_row_count);
            if new_row_count > 0 {
                self.timeline_list.scroll_to_reveal_item(new_row_count - 1);
            }
        } else if new_row_count > prev_row_count && new_first_id != prev_first_id {
            let added = new_row_count - prev_row_count;
            self.timeline_list.splice(0..0, added);
        } else {
            self.timeline_list.splice(0..prev_row_count, new_row_count);
        }

        self.request_missing_media();
    }

    fn request_missing_media(&mut self) {
        if !self.settings.media.auto_download_previews {
            return;
        }
        let start = self.cached_messages.len().saturating_sub(100);
        for msg in &self.cached_messages[start..] {
            if let Some(lp) = msg.link_preview()
                && let Some(ref thumb) = lp.thumbnail
                && !self.downloaded_files.contains_key(&thumb.id)
                && !self.requested_files.contains(&thumb.id)
                && (thumb.downloaded_path().is_some()
                    || self.settings.media.auto_downloads(thumb.size))
            {
                self.requested_files.insert(thumb.id);
                self.send(GuiCommand::EnsureFileDownloaded {
                    file_id: thumb.id,
                    path: thumb.local_path.clone(),
                });
            }
            let Some(media) = msg.media() else {
                continue;
            };
            if let Some(preview) = media.inline_preview()
                && !self.downloaded_files.contains_key(&preview.id)
                && !self.requested_files.contains(&preview.id)
                && (preview.downloaded_path().is_some()
                    || self.settings.media.auto_downloads(preview.size))
            {
                self.requested_files.insert(preview.id);
                self.send(GuiCommand::EnsureFileDownloaded {
                    file_id: preview.id,
                    path: preview.local_path.clone(),
                });
            }
            if media.kind == MediaKind::Animation
                && !self.downloaded_files.contains_key(&media.file.id)
                && !self.requested_files.contains(&media.file.id)
                && (media.file.downloaded_path().is_some() || media.file.size <= 12 * 1024 * 1024)
            {
                self.requested_files.insert(media.file.id);
                self.send(GuiCommand::EnsureAnimationReady {
                    file_id: media.file.id,
                    path: media.file.local_path.clone(),
                });
            }
            if let Some(ref b64) = media.minithumbnail
                && !self.minithumbnails.contains_key(&msg.id())
                && let Some(bytes) = decode_base64(b64)
            {
                self.minithumbnails.insert(
                    msg.id(),
                    Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes)),
                );
            }
        }
    }

    fn activate_sticker_set(&mut self, set: StickerSetEntry) {
        for st in &set.stickers {
            if let Some(p) = st.preview.as_ref().or(st.preview_fallback.as_ref())
                && !self.downloaded_files.contains_key(&p.id)
                && !self.requested_files.contains(&p.id)
            {
                self.requested_files.insert(p.id);
                self.send(GuiCommand::EnsureFileDownloaded {
                    file_id: p.id,
                    path: p.local_path.clone(),
                });
            }
        }
        self.sticker_popover.active_set = Some(set);
    }

    fn handle_event(&mut self, event: GuiEvent, cx: &mut Context<Self>) {
        match event {
            GuiEvent::AuthPrompt(prompt) => {
                self.qr_image = match &prompt {
                    AuthPrompt::QrCode { qr_png, .. } if !qr_png.is_empty() => Some(Arc::new(
                        Image::from_bytes(ImageFormat::Png, qr_png.clone()),
                    )),
                    _ => None,
                };
                self.auth = prompt;
                self.auth_input.update(cx, |i, cx| i.clear(cx));
                self.auth_input_secondary.update(cx, |i, cx| i.clear(cx));
                self.auth_error = None;
            }
            GuiEvent::AuthError(msg) => {
                self.auth_error = Some(msg);
            }
            GuiEvent::StoreUpdated { sidebar, timeline } => {
                if sidebar {
                    self.refresh_sidebar_cache(cx);
                }
                if timeline {
                    self.refresh_timeline_cache();
                }
            }
            GuiEvent::Status(msg, is_err) => {
                self.status = Some((msg, is_err));
            }
            GuiEvent::FilesPicked(paths) => {
                let any_photo = paths.iter().any(tgrs_app::photo::can_send_as_photo);
                if any_photo {
                    self.overlay = ActiveOverlay::SendAsPrompt { paths };
                } else {
                    self.send(GuiCommand::SendFiles {
                        paths,
                        send_as: SendAs::Files,
                    });
                }
            }
            GuiEvent::SearchResults(results) => {
                if let ActiveOverlay::SearchMessages { results: ref mut r } = self.overlay {
                    *r = results;
                }
            }
            GuiEvent::PinnedLoaded(messages) => {
                self.overlay = ActiveOverlay::PinnedMessages { messages };
            }
            GuiEvent::ReactionsLoaded { .. } => {}
            GuiEvent::SharedMediaLoaded {
                chat_id,
                filter,
                items,
                append,
            } => {
                // Download thumbnails (and transcode GIFs) for loaded shared media items.
                let mut dl_files = Vec::new();
                let mut dl_anims = Vec::new();
                for msg in &items {
                    if let Some(media) = msg.media() {
                        if let Some(prev) = media.inline_preview()
                            && !self.downloaded_files.contains_key(&prev.id)
                            && !self.requested_files.contains(&prev.id)
                        {
                            self.requested_files.insert(prev.id);
                            dl_files.push((prev.id, prev.local_path.clone()));
                        }
                        if media.kind == MediaKind::Animation
                            && (media.file.downloaded_path().is_some()
                                || media.file.size <= 8 * 1024 * 1024)
                            && !self.downloaded_files.contains_key(&media.file.id)
                            && !self.requested_files.contains(&media.file.id)
                        {
                            self.requested_files.insert(media.file.id);
                            dl_anims.push((media.file.id, media.file.local_path.clone()));
                        }
                    }
                    if let Some(lp) = msg.link_preview()
                        && let Some(ref thumb) = lp.thumbnail
                        && !self.downloaded_files.contains_key(&thumb.id)
                        && !self.requested_files.contains(&thumb.id)
                    {
                        self.requested_files.insert(thumb.id);
                        dl_files.push((thumb.id, thumb.local_path.clone()));
                    }
                }
                for (file_id, path) in dl_files {
                    self.send(GuiCommand::EnsureFileDownloaded { file_id, path });
                }
                for (file_id, path) in dl_anims {
                    self.send(GuiCommand::EnsureAnimationReady { file_id, path });
                }
                if let ActiveOverlay::Profile {
                    chat_id: cur_chat,
                    active_tab,
                    items: ref mut existing,
                    ref mut loading,
                } = self.overlay
                    && cur_chat == chat_id
                    && active_tab == filter
                {
                    if append {
                        existing.extend(items);
                    } else {
                        *existing = items;
                    }
                    *loading = false;
                }
            }
            GuiEvent::StickerSetsLoaded(sets) => {
                let first = sets.first().cloned();
                self.sticker_popover.sets = sets;
                self.sticker_popover.open = true;
                if self.sticker_popover.active_set.is_none()
                    && let Some(set) = first
                {
                    if !set.stickers.is_empty() {
                        // Synthetic sets like "Recent" (id == 0) already carry their stickers.
                        self.activate_sticker_set(set);
                    } else {
                        self.send(GuiCommand::LoadStickerSet(set.id));
                    }
                }
            }
            GuiEvent::StickerSetLoaded(set) => {
                self.activate_sticker_set(set);
                self.sticker_popover.open = true;
            }
            GuiEvent::SessionsLoaded(sessions) => {
                self.overlay = ActiveOverlay::Sessions { sessions };
            }
            GuiEvent::StorageLoaded(usage) => {
                self.overlay = ActiveOverlay::Storage { usage: Some(usage) };
            }
            GuiEvent::BlockedLoaded(blocked) => {
                self.overlay = ActiveOverlay::BlockedList { blocked };
            }
            GuiEvent::PrivacyLoaded(settings) => {
                self.overlay = ActiveOverlay::PrivacySettings {
                    settings: Some(settings),
                };
            }
            GuiEvent::NotificationSettingsLoaded(settings) => {
                self.overlay = ActiveOverlay::NotificationSettings {
                    settings: Some(settings),
                };
            }
            GuiEvent::FileReady { file_id, path } => {
                self.downloaded_files.insert(file_id, path);
            }
            GuiEvent::InlineResultsLoaded(resp) => {
                // Download thumbnails immediately and transcode GIFs so inline squares play!
                let mut dl_files = Vec::new();
                let mut dl_anims = Vec::new();
                for res in resp.results.iter().take(24) {
                    if let Some(ref prev) = res.preview
                        && !self.downloaded_files.contains_key(&prev.id)
                        && !self.requested_files.contains(&prev.id)
                    {
                        self.requested_files.insert(prev.id);
                        dl_files.push((prev.id, prev.local_path.clone()));
                    }
                    if res.kind == InlineResultKind::Gif
                        && let Some(ref anim) = res.animation
                        && (anim.downloaded_path().is_some() || anim.size <= 8 * 1024 * 1024)
                        && !self.downloaded_files.contains_key(&anim.id)
                        && !self.requested_files.contains(&anim.id)
                    {
                        self.requested_files.insert(anim.id);
                        dl_anims.push((anim.id, anim.local_path.clone()));
                    }
                }
                for (file_id, path) in dl_files {
                    self.send(GuiCommand::EnsureFileDownloaded { file_id, path });
                }
                for (file_id, path) in dl_anims {
                    self.send(GuiCommand::EnsureAnimationReady { file_id, path });
                }
                if let Some(iq) = self.inline_query.as_mut()
                    && iq.bot_username.eq_ignore_ascii_case(&resp.bot_username)
                    && iq.query == resp.query
                {
                    iq.loading = false;
                    iq.error = None;
                    iq.response = Some(resp);
                }
            }
            GuiEvent::InlineQueryFailed {
                bot_username,
                query,
                message,
            } => {
                if let Some(iq) = self.inline_query.as_mut()
                    && iq.bot_username.eq_ignore_ascii_case(&bot_username)
                    && iq.query == query
                {
                    iq.loading = false;
                    iq.error = Some(message);
                }
            }
        }
    }

    fn render_auth_screen(&mut self, cx: &mut Context<Self>) -> Div {
        let (title, hint, show_qr_btn, show_secondary) = match &self.auth {
            AuthPrompt::Connecting => (
                "Connecting to Telegram…",
                "Initializing TDLib session",
                false,
                false,
            ),
            AuthPrompt::Login => (
                "Sign in to Telegram",
                "Enter your phone number with country code, or sign in with QR code.",
                true,
                false,
            ),
            AuthPrompt::QrCode { .. } => (
                "Scan QR Code",
                "Open Telegram on your phone → Settings → Devices → Link Desktop Device.",
                false,
                false,
            ),
            AuthPrompt::Code => (
                "Verification Code",
                "Enter the login code sent by Telegram.",
                false,
                false,
            ),
            AuthPrompt::EmailAddress => {
                ("Email Address", "Enter your email address.", false, false)
            }
            AuthPrompt::EmailCode => (
                "Email Code",
                "Enter the code sent to your email.",
                false,
                false,
            ),
            AuthPrompt::Password => (
                "Two-Step Verification",
                "Enter your Telegram cloud password.",
                false,
                false,
            ),
            AuthPrompt::Registration => (
                "Create Account",
                "Enter your first name (and optional last name).",
                false,
                true,
            ),
            AuthPrompt::Ready => ("Ready", "", false, false),
        };

        let is_connecting = self.auth == AuthPrompt::Connecting;
        let is_qr = matches!(self.auth, AuthPrompt::QrCode { .. });

        div()
            .flex()
            .flex_1()
            .items_center()
            .justify_center()
            .bg(NightPalette::bg())
            .child(
                div()
                    .w(px(420.))
                    .p(px(28.))
                    .rounded(px(14.))
                    .bg(NightPalette::surface())
                    .border_1()
                    .border_color(NightPalette::popover_border())
                    .flex()
                    .flex_col()
                    .gap(px(14.))
                    .child(
                        div()
                            .text_lg()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(NightPalette::text_primary())
                            .child(title),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_color(NightPalette::text_secondary())
                            .child(hint),
                    )
                    .when_some(self.auth_error.clone(), |this, err| {
                        this.child(
                            div()
                                .text_sm()
                                .text_color(NightPalette::danger())
                                .child(err),
                        )
                    })
                    .when_some(self.qr_image.clone(), |this, qr_img| {
                        this.child(
                            div().flex().justify_center().py(px(8.)).child(
                                div()
                                    .p(px(10.))
                                    .rounded(px(12.))
                                    .bg(rgb(0xFFFFFF))
                                    .child(img(qr_img).w(px(220.)).h(px(220.))),
                            ),
                        )
                    })
                    .when(!is_connecting && !is_qr, |this| {
                        this.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(px(8.))
                                .bg(NightPalette::surface_elevated())
                                .child(self.auth_input.clone()),
                        )
                    })
                    .when(show_secondary, |this| {
                        this.child(
                            div()
                                .px(px(12.))
                                .py(px(8.))
                                .rounded(px(8.))
                                .bg(NightPalette::surface_elevated())
                                .child(self.auth_input_secondary.clone()),
                        )
                    })
                    .when(!is_connecting && !is_qr, |this| {
                        this.child(
                            div()
                                .flex()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .id("auth-continue")
                                        .px(px(16.))
                                        .py(px(8.))
                                        .rounded(px(8.))
                                        .bg(NightPalette::accent())
                                        .hover(|s| s.bg(rgb(0x5E94CE)))
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::MEDIUM)
                                        .text_color(rgb(0xFFFFFF))
                                        .cursor_pointer()
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.submit_auth(cx);
                                        }))
                                        .child("Continue"),
                                )
                                .when(show_qr_btn, |row| {
                                    row.child(
                                        div()
                                            .id("auth-qr")
                                            .px(px(14.))
                                            .py(px(8.))
                                            .rounded(px(8.))
                                            .bg(NightPalette::surface_elevated())
                                            .hover(|s| s.bg(NightPalette::surface_hover()))
                                            .text_sm()
                                            .text_color(NightPalette::accent_text())
                                            .cursor_pointer()
                                            .on_click(cx.listener(|this, _, _, _| {
                                                this.send(GuiCommand::Auth(AuthAnswer::QrCode));
                                            }))
                                            .child("Log in with QR Code"),
                                    )
                                }),
                        )
                    }),
            )
    }

    fn render_sidebar(&mut self, cx: &mut Context<Self>) -> Div {
        let sidebar_w = self.settings.gui.sidebar_width as f32;
        let open_chat_id = self.store.open_chat_id_i64();
        if self.forum_sidebar_chat_id == Some(open_chat_id)
            && open_chat_id != 0
            && self.store.open_chat_is_forum()
        {
            return self.render_forum_topics_sidebar(sidebar_w, open_chat_id, cx);
        }
        let chat_count = self.cached_chats.len();

        let top_bar = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .py(px(10.))
            .child(icon_btn(
                "btn-menu",
                "icons/menu.svg",
                matches!(self.overlay, ActiveOverlay::MainMenu),
                cx.listener(|this, _, _, cx| {
                    this.overlay = if matches!(this.overlay, ActiveOverlay::MainMenu) {
                        ActiveOverlay::None
                    } else {
                        ActiveOverlay::MainMenu
                    };
                    cx.notify();
                }),
            ))
            .child(
                div()
                    .flex_1()
                    .px(px(14.))
                    .py(px(6.))
                    .rounded(px(18.))
                    .bg(NightPalette::surface_elevated())
                    .text_sm()
                    .child(self.search_input.clone()),
            );

        let folder_tabs = div()
            .flex()
            .items_center()
            .gap(px(4.))
            .px(px(10.))
            .border_b_1()
            .border_color(NightPalette::border())
            .child(folder_tab_el(
                "tab-all",
                "All Chats",
                !self.show_archived,
                cx.listener(|this, _, _, cx| {
                    if this.show_archived {
                        this.show_archived = false;
                        this.refresh_sidebar_cache(cx);
                    }
                }),
            ))
            .child(folder_tab_el(
                "tab-archived",
                "Archived",
                self.show_archived,
                cx.listener(|this, _, _, cx| {
                    if !this.show_archived {
                        this.show_archived = true;
                        this.refresh_sidebar_cache(cx);
                    }
                }),
            ));

        let chat_list = uniform_list(
            "sidebar-chats",
            chat_count,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                range
                    .map(|idx| {
                        let c = &this.cached_chats[idx];
                        let cid = c.chat_id;
                        let is_selected = cid == open_chat_id;
                        let draft = this.store.draft(cid, None);
                        let (last_text, last_time) = c
                            .last_message
                            .as_ref()
                            .map(|m| {
                                (
                                    m.pinned_strip_preview(32),
                                    format_short_timestamp(m.timestamp()),
                                )
                            })
                            .unwrap_or_default();
                        let snippet = if !draft.is_empty() {
                            format!("Draft: {draft}")
                        } else {
                            last_text
                        };
                        let bg = if is_selected {
                            NightPalette::surface_selected()
                        } else {
                            NightPalette::surface()
                        };
                        let hover_bg = if is_selected {
                            NightPalette::surface_selected_hover()
                        } else {
                            NightPalette::surface_hover()
                        };

                        div()
                            .id(("chat-row", idx))
                            .h(px(62.))
                            .w_full()
                            .px(px(10.))
                            .flex()
                            .items_center()
                            .gap(px(11.))
                            .bg(bg)
                            .hover(move |s| s.bg(hover_bg))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |this, _, _, cx| {
                                    this.open_chat(cid, cx);
                                }),
                            )
                            .on_mouse_down(
                                MouseButton::Right,
                                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                                    this.context_menu = Some(ContextMenu::Chat {
                                        chat_id: cid,
                                        position: ev.position,
                                    });
                                    cx.notify();
                                }),
                            )
                            .child(
                                if let Some(avatar_path) = c
                                    .photo
                                    .as_ref()
                                    .and_then(|p| this.downloaded_files.get(&p.id).cloned())
                                {
                                    div()
                                        .size(px(44.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .overflow_hidden()
                                        .child(
                                            img(avatar_path)
                                                .size(px(44.))
                                                .rounded_full()
                                                .object_fit(ObjectFit::Cover),
                                        )
                                } else {
                                    div()
                                        .size(px(44.))
                                        .flex_shrink_0()
                                        .rounded_full()
                                        .bg(avatar_color(cid))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(rgb(0xFFFFFF))
                                        .child(initials_of(&c.chat_name))
                                },
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(3.))
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_sm()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(NightPalette::text_primary())
                                                    .child(c.chat_name.clone()),
                                            )
                                            .child(
                                                div()
                                                    .flex_shrink_0()
                                                    .text_xs()
                                                    .text_color(if is_selected {
                                                        NightPalette::meta_out()
                                                    } else {
                                                        NightPalette::text_secondary()
                                                    })
                                                    .child(last_time),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(px(6.))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_xs()
                                                    .text_color(if is_selected {
                                                        NightPalette::text_primary()
                                                    } else {
                                                        NightPalette::text_secondary()
                                                    })
                                                    .child(snippet),
                                            )
                                            .when(c.unread_count > 0, |row| {
                                                let (b_bg, b_fg) = if is_selected {
                                                    (
                                                        rgb(0xFFFFFF),
                                                        NightPalette::surface_selected(),
                                                    )
                                                } else if c.is_muted {
                                                    (NightPalette::badge_muted(), rgb(0xFFFFFF))
                                                } else {
                                                    (NightPalette::badge_unread(), rgb(0xFFFFFF))
                                                };
                                                row.child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .px(px(6.))
                                                        .py(px(1.))
                                                        .rounded(px(10.))
                                                        .bg(b_bg)
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                                        .text_color(b_fg)
                                                        .child(c.unread_count.to_string()),
                                                )
                                            })
                                            .when(c.unread_count == 0 && c.is_pinned, |row| {
                                                row.child(
                                                    svg()
                                                        .path("icons/pin.svg")
                                                        .size(px(14.))
                                                        .text_color(if is_selected {
                                                            NightPalette::meta_out()
                                                        } else {
                                                            NightPalette::text_secondary()
                                                        }),
                                                )
                                            }),
                                    ),
                            )
                    })
                    .collect()
            }),
        )
        .track_scroll(&self.sidebar_scroll)
        .flex_1();

        div()
            .w(px(sidebar_w))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(NightPalette::surface())
            .border_r_1()
            .border_color(NightPalette::border())
            .child(top_bar)
            .child(folder_tabs)
            .child(chat_list)
    }

    fn render_forum_topics_sidebar(
        &mut self,
        sidebar_w: f32,
        chat_id: i64,
        cx: &mut Context<Self>,
    ) -> Div {
        let forum_name = self
            .store
            .name_of_open_chat_id()
            .unwrap_or_else(|| format!("Forum {chat_id}"));
        let open_topic_id = self.store.open_topic_id();
        let topics = self.store.open_chat_topics_snapshot();
        let topic_count = topics.len();

        let header = div()
            .h(px(56.))
            .px(px(10.))
            .border_b_1()
            .border_color(NightPalette::border())
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .id("forum-back")
                    .size(px(34.))
                    .rounded_full()
                    .hover(|s| s.bg(NightPalette::surface_hover()))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_base()
                    .text_color(NightPalette::text_primary())
                    .on_click(cx.listener(|this, _, _, cx| {
                        this.forum_sidebar_chat_id = None;
                        cx.notify();
                    }))
                    .child("←"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .overflow_hidden()
                            .whitespace_nowrap()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(NightPalette::text_primary())
                            .child(forum_name),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(NightPalette::text_secondary())
                            .child(if topic_count == 0 {
                                "Loading topics…".to_owned()
                            } else {
                                format!("{topic_count} topics")
                            }),
                    ),
            );

        let all_selected = open_topic_id.is_none();
        let all_row = div()
            .id("topic-all")
            .h(px(54.))
            .w_full()
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(11.))
            .bg(if all_selected {
                NightPalette::surface_selected()
            } else {
                NightPalette::surface()
            })
            .hover(move |s| {
                s.bg(if all_selected {
                    NightPalette::surface_selected_hover()
                } else {
                    NightPalette::surface_hover()
                })
            })
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.timeline_list.reset(0);
                this.send(GuiCommand::SelectTopic(None));
                cx.notify();
            }))
            .child(
                div()
                    .size(px(38.))
                    .flex_shrink_0()
                    .rounded_full()
                    .bg(NightPalette::surface_elevated())
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_sm()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(NightPalette::accent_text())
                    .child("☰"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(NightPalette::text_primary())
                            .child("All messages"),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(NightPalette::text_secondary())
                            .child("View entire forum"),
                    ),
            );

        let topic_rows = topics.into_iter().map(|t| {
            let tid = t.topic_id;
            let is_selected = open_topic_id == Some(tid);
            let (last_text, last_time) = t
                .last_message
                .as_ref()
                .map(|m| {
                    (
                        m.pinned_strip_preview(32),
                        format_short_timestamp(m.timestamp()),
                    )
                })
                .unwrap_or_default();
            let bg = if is_selected {
                NightPalette::surface_selected()
            } else {
                NightPalette::surface()
            };
            let hover_bg = if is_selected {
                NightPalette::surface_selected_hover()
            } else {
                NightPalette::surface_hover()
            };

            div()
                .id(("topic-row", tid as usize))
                .h(px(60.))
                .w_full()
                .px(px(10.))
                .flex()
                .items_center()
                .gap(px(11.))
                .bg(bg)
                .hover(move |s| s.bg(hover_bg))
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.timeline_list.reset(0);
                    this.send(GuiCommand::SelectTopic(Some(tid)));
                    cx.notify();
                }))
                .child(
                    div()
                        .size(px(38.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(avatar_color(i64::from(tid)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(rgb(0xFFFFFF))
                        .child("#"),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(NightPalette::text_primary())
                                        .child(t.name),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .text_xs()
                                        .text_color(if is_selected {
                                            NightPalette::meta_out()
                                        } else {
                                            NightPalette::text_secondary()
                                        })
                                        .child(last_time),
                                ),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(6.))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .text_color(if is_selected {
                                            NightPalette::meta_out()
                                        } else {
                                            NightPalette::text_secondary()
                                        })
                                        .child(last_text),
                                )
                                .when(t.unread_count > 0, |row| {
                                    let (b_bg, b_fg) = if is_selected {
                                        (rgb(0xFFFFFF), NightPalette::surface_selected())
                                    } else if t.is_muted {
                                        (NightPalette::badge_muted(), rgb(0xFFFFFF))
                                    } else {
                                        (NightPalette::badge_unread(), rgb(0xFFFFFF))
                                    };
                                    row.child(
                                        div()
                                            .flex_shrink_0()
                                            .px(px(6.))
                                            .py(px(1.))
                                            .rounded(px(10.))
                                            .bg(b_bg)
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(b_fg)
                                            .child(t.unread_count.to_string()),
                                    )
                                }),
                        ),
                )
        });

        div()
            .w(px(sidebar_w))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(NightPalette::surface())
            .border_r_1()
            .border_color(NightPalette::border())
            .child(header)
            .child(
                div()
                    .id("forum-topics-scroll")
                    .flex_1()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .child(all_row)
                    .children(topic_rows),
            )
    }

    fn render_chat_pane(&mut self, cx: &mut Context<Self>) -> Div {
        let chat_id = self.store.open_chat_id_i64();
        if chat_id == 0 {
            return div()
                .flex_1()
                .h_full()
                .bg(NightPalette::bg())
                .flex()
                .items_center()
                .justify_center()
                .child(
                    div()
                        .px(px(14.))
                        .py(px(6.))
                        .rounded(px(14.))
                        .bg(NightPalette::date_pill())
                        .text_sm()
                        .text_color(NightPalette::text_primary())
                        .child("Select a chat to start messaging"),
                );
        }

        let chat_title = self
            .store
            .name_of_open_chat_id()
            .unwrap_or_else(|| format!("Chat {chat_id}"));
        let is_forum = self.store.open_chat_is_forum();
        let activity = self.store.open_chat_activity(std::time::Instant::now());
        let user_status = self.store.open_chat_user_status();
        let is_online_or_active = activity.is_some() || user_status == "Online";
        let subtitle = activity
            .or_else(|| {
                self.store
                    .open_topic()
                    .map(|t| format!("Topic: {}", t.name))
            })
            .or_else(|| (!user_status.is_empty()).then_some(user_status))
            .or_else(|| {
                self.store
                    .profile(chat_id)
                    .map(|p| p.status)
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| {
                if is_forum {
                    "forum".to_owned()
                } else {
                    String::new()
                }
            });

        // Header: either Multi-Selection Bar (when messages are selected) or normal Chat Header.
        let header = if !self.selected_messages.is_empty() {
            let count = self.selected_messages.len();
            let ids: Vec<i64> = self.selected_messages.iter().copied().collect();
            let ids_fwd = ids.clone();
            div()
                .h(px(56.))
                .px(px(16.))
                .flex()
                .items_center()
                .justify_between()
                .bg(NightPalette::surface())
                .border_b_1()
                .border_color(NightPalette::border())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .id("sel-fwd")
                                .px(px(14.))
                                .py(px(6.))
                                .rounded(px(6.))
                                .bg(NightPalette::accent())
                                .hover(|s| s.bg(rgb(0x5E94CE)))
                                .text_sm()
                                .text_color(rgb(0xFFFFFF))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.overlay = ActiveOverlay::ForwardPicker {
                                        from_chat_id: chat_id,
                                        message_ids: ids_fwd.clone(),
                                    };
                                    this.selected_messages.clear();
                                    cx.notify();
                                }))
                                .child(format!("Forward ({count})")),
                        )
                        .child(
                            div()
                                .id("sel-del")
                                .px(px(14.))
                                .py(px(6.))
                                .rounded(px(6.))
                                .bg(NightPalette::surface_elevated())
                                .hover(|s| s.bg(NightPalette::surface_hover()))
                                .text_sm()
                                .text_color(NightPalette::danger())
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.send(GuiCommand::DeleteMessages {
                                        chat_id,
                                        message_ids: ids.clone(),
                                        revoke: true,
                                    });
                                    this.selected_messages.clear();
                                    cx.notify();
                                }))
                                .child(format!("Delete ({count})")),
                        ),
                )
                .child(
                    div()
                        .id("sel-clear")
                        .px(px(12.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .hover(|s| s.bg(NightPalette::surface_elevated()))
                        .text_sm()
                        .text_color(NightPalette::accent_text())
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.selected_messages.clear();
                            cx.notify();
                        }))
                        .child("Cancel"),
                )
        } else {
            div()
                .h(px(56.))
                .px(px(16.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .bg(NightPalette::surface())
                .border_b_1()
                .border_color(NightPalette::border())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .child(
                            div()
                                .overflow_hidden()
                                .whitespace_nowrap()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(NightPalette::text_primary())
                                .child(chat_title),
                        )
                        .when(!subtitle.is_empty(), |col| {
                            col.child(
                                div()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .text_color(if is_online_or_active {
                                        NightPalette::accent_text()
                                    } else {
                                        NightPalette::text_secondary()
                                    })
                                    .child(subtitle),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .when(is_forum, |row| {
                            row.child(icon_btn(
                                "btn-topics",
                                "icons/topics.svg",
                                self.forum_sidebar_chat_id == Some(chat_id),
                                cx.listener(move |this, _, _, cx| {
                                    if this.forum_sidebar_chat_id == Some(chat_id) {
                                        this.forum_sidebar_chat_id = None;
                                    } else {
                                        this.forum_sidebar_chat_id = Some(chat_id);
                                        this.send(GuiCommand::LoadTopics(chat_id));
                                    }
                                    cx.notify();
                                }),
                            ))
                        })
                        .child(icon_btn(
                            "btn-search",
                            "icons/search.svg",
                            matches!(self.overlay, ActiveOverlay::SearchMessages { .. }),
                            cx.listener(|this, _, _, cx| {
                                this.overlay = ActiveOverlay::SearchMessages {
                                    results: Vec::new(),
                                };
                                cx.notify();
                            }),
                        ))
                        .child(icon_btn(
                            "btn-pins",
                            "icons/pin.svg",
                            matches!(self.overlay, ActiveOverlay::PinnedMessages { .. }),
                            cx.listener(move |this, _, _, _| {
                                this.send(GuiCommand::LoadPinnedMessages(chat_id));
                            }),
                        ))
                        .child(icon_btn(
                            "btn-info",
                            "icons/info.svg",
                            matches!(self.overlay, ActiveOverlay::Profile { .. }),
                            cx.listener(move |this, _, _, cx| {
                                if matches!(
                                    this.overlay,
                                    ActiveOverlay::Profile {
                                        chat_id: cur,
                                        ..
                                    } if cur == chat_id
                                ) {
                                    this.overlay = ActiveOverlay::None;
                                    cx.notify();
                                } else {
                                    this.open_profile(chat_id, cx);
                                }
                            }),
                        ))
                        .child(icon_btn(
                            "btn-more",
                            "icons/more.svg",
                            false,
                            cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                                this.context_menu = Some(ContextMenu::Chat {
                                    chat_id,
                                    position: ev.position(),
                                });
                                cx.notify();
                            }),
                        )),
                )
        };

        // True bottom-anchored virtualized chat timeline (`ListAlignment::Bottom`).
        let timeline = list(
            self.timeline_list.clone(),
            cx.processor(move |this, ix, _window, cx| {
                // Auto-load older messages when rendering near the top of history.
                if ix <= 4 && !this.cached_messages.is_empty() {
                    this.send(GuiCommand::LoadMoreHistory);
                }
                let Some(row) = this.timeline_rows.get(ix) else {
                    return div().into_any_element();
                };
                match row {
                    TimelineRow::DateDivider(day) => div()
                        .w_full()
                        .py(px(8.))
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .px(px(12.))
                                .py(px(3.))
                                .rounded(px(12.))
                                .bg(NightPalette::date_pill())
                                .text_xs()
                                .font_weight(gpui::FontWeight::MEDIUM)
                                .text_color(NightPalette::text_primary())
                                .child(day.clone()),
                        )
                        .into_any_element(),
                    TimelineRow::Message {
                        msg_index,
                        is_grouped,
                    } => {
                        let Some(msg) = this.cached_messages.get(*msg_index) else {
                            return div().into_any_element();
                        };
                        this.render_message_row(chat_id, msg, *is_grouped, cx)
                            .into_any_element()
                    }
                }
            }),
        )
        .flex_1()
        .w_full();

        let composer_area = self.render_composer(chat_id, cx);

        div()
            .flex_1()
            .h_full()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(NightPalette::bg())
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, _| {
                    this.dragging_select = false;
                    this.drag_anchor_msg = None;
                }),
            )
            .child(header)
            .child(timeline)
            .child(composer_area)
    }

    fn render_message_row(
        &self,
        chat_id: i64,
        msg: &MessageEntry,
        is_grouped: bool,
        cx: &mut Context<Self>,
    ) -> Div {
        let mid = msg.id();
        let me_id = self.store.me();
        let sender_ref = msg.sender();
        let sender_id = match sender_ref {
            TdMessageSender::User(uid) => uid,
            TdMessageSender::Chat(cid) => cid,
        };
        let is_outgoing = matches!(sender_ref, TdMessageSender::User(uid) if uid == me_id);
        let is_selected = self.selected_messages.contains(&mid);

        let sender = self
            .store
            .sender_name(sender_ref)
            .or_else(|| {
                (!is_outgoing)
                    .then(|| self.store.name_of_open_chat_id())
                    .flatten()
            })
            .unwrap_or_else(|| {
                if is_outgoing {
                    "You".to_owned()
                } else {
                    "Unknown".to_owned()
                }
            });

        let mut meta = format_short_timestamp(msg.timestamp());
        if msg.is_edited() {
            meta = format!("edited {meta}");
        }
        if is_outgoing {
            let last_read_outbox = self.store.last_read_outbox_message_id();
            if last_read_outbox >= mid {
                meta.push_str(" ✓✓");
            } else {
                meta.push_str(" ✓");
            }
        }

        let media = msg.media();
        let is_sticker = media.is_some_and(|m| m.kind == MediaKind::Sticker);
        let is_animation = media.is_some_and(|m| m.kind == MediaKind::Animation);
        let is_external_media =
            media.is_some_and(|m| !matches!(m.kind, MediaKind::Sticker | MediaKind::Animation));
        let file_path = media.and_then(|m| {
            if m.kind == MediaKind::Animation
                && let Some(anim) = self.downloaded_files.get(&m.file.id)
            {
                return Some(anim.clone());
            }
            m.inline_preview()
                .and_then(|p| self.downloaded_files.get(&p.id).cloned())
        });
        let minithumb = self.minithumbnails.get(&mid).cloned();
        let has_visual = file_path.is_some() || minithumb.is_some();
        let transparent_sticker = is_sticker && has_visual;
        let (pw, ph) = media
            .map(|m| fit_media_box(m.width, m.height, is_sticker))
            .unwrap_or((240.0, 180.0));

        let reply_info = msg.reply_to().map(|r| match r {
            tgrs_core::model::TdMessageReplyTo::Message(rm) => {
                if let Some(&ridx) = self.cached_message_index.get(&rm.message_id)
                    && let Some(target) = self.cached_messages.get(ridx)
                {
                    let rsender = self
                        .store
                        .sender_name(target.sender())
                        .unwrap_or_else(|| "Message".to_owned());
                    (rsender, target.pinned_strip_preview(48))
                } else {
                    ("Reply".to_owned(), format!("Message #{}", rm.message_id))
                }
            }
            tgrs_core::model::TdMessageReplyTo::Story(_) => {
                ("Story".to_owned(), "Replied to story".to_owned())
            }
        });

        let text = msg.message_content_to_string();
        let first_link = msg.links().into_iter().next();

        let bubble_bg = if transparent_sticker {
            gpui::rgba(0x00000000)
        } else if is_outgoing {
            NightPalette::bubble_out()
        } else {
            NightPalette::bubble_in()
        };

        let bubble =
            div()
                .max_w(px(MSG_MAX_WIDTH))
                .px(if transparent_sticker { px(2.) } else { px(12.) })
                .py(if transparent_sticker { px(2.) } else { px(7.) })
                .rounded(px(12.))
                .bg(bubble_bg)
                .flex()
                .flex_col()
                .gap(px(3.))
                .when(!is_outgoing && !is_grouped && !transparent_sticker, |b| {
                    b.child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(avatar_color(sender_id))
                            .child(sender),
                    )
                })
                .when_some(reply_info, |b, (rsender, rtext)| {
                    b.child(
                        div()
                            .flex()
                            .gap(px(6.))
                            .px(px(8.))
                            .py(px(3.))
                            .rounded(px(6.))
                            .bg(NightPalette::reply_bg())
                            .border_l_2()
                            .border_color(NightPalette::accent_text())
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(NightPalette::accent_text())
                                            .child(rsender),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_color(NightPalette::text_secondary())
                                            .child(rtext),
                                    ),
                            ),
                    )
                })
                .when_some(file_path.clone(), |b, path| {
                    let preview_el = img(path)
                        .w(px(pw))
                        .h(px(ph))
                        .object_fit(ObjectFit::Contain)
                        .rounded(px(if is_sticker { 0. } else { 8. }));
                    if is_external_media {
                        b.child(
                            div()
                                .id(("media-open", mid as usize))
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.send(GuiCommand::OpenMedia(mid));
                                }))
                                .child(preview_el),
                        )
                    } else {
                        b.child(preview_el)
                    }
                })
                .when(file_path.is_none() && minithumb.is_some(), |b| {
                    if let Some(mini) = minithumb {
                        let mini_el = img(mini)
                            .w(px(pw))
                            .h(px(ph))
                            .object_fit(ObjectFit::Contain)
                            .rounded(px(8.));
                        if is_external_media {
                            b.child(
                                div()
                                    .id(("media-mini-open", mid as usize))
                                    .cursor_pointer()
                                    .on_click(cx.listener(move |this, _, _, _| {
                                        this.send(GuiCommand::OpenMedia(mid));
                                    }))
                                    .child(mini_el),
                            )
                        } else {
                            b.child(mini_el)
                        }
                    } else {
                        b
                    }
                })
                .when_some(media, |b, m| {
                    if has_visual && (is_sticker || is_animation || m.kind == MediaKind::Photo) {
                        b
                    } else {
                        let label = format!(
                            "{} · {} ({})",
                            m.kind.label(),
                            m.suggested_file_name(),
                            format_size(m.file.size)
                        );
                        b.child(
                            div()
                                .id(("open-media", mid as usize))
                                .px(px(8.))
                                .py(px(5.))
                                .rounded(px(8.))
                                .bg(NightPalette::surface_elevated())
                                .hover(|s| s.bg(NightPalette::surface_hover()))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap(px(8.))
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.send(GuiCommand::OpenMedia(mid));
                                }))
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(NightPalette::text_primary())
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(NightPalette::accent_text())
                                        .child("Open"),
                                ),
                        )
                    }
                })
                .when(!text.is_empty() && !transparent_sticker, |b| {
                    b.child(
                        div()
                            .text_sm()
                            .text_color(NightPalette::text_primary())
                            .child(text),
                    )
                })
                .when_some(msg.link_preview().cloned(), |b, lp| {
                    let lp_url = lp.url.clone();
                    let thumb_path = lp
                        .thumbnail
                        .as_ref()
                        .and_then(|t| self.downloaded_files.get(&t.id).cloned());
                    let desc = if lp.description.chars().count() > 180 {
                        format!("{}…", lp.description.chars().take(179).collect::<String>())
                    } else {
                        lp.description.clone()
                    };
                    let text_col = div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .when(!lp.site_name.is_empty(), |col| {
                            col.child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(NightPalette::accent_text())
                                    .child(lp.site_name.clone()),
                            )
                        })
                        .when(!lp.title.is_empty(), |col| {
                            col.child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(NightPalette::text_primary())
                                    .child(lp.title.clone()),
                            )
                        })
                        .when(!desc.is_empty(), |col| {
                            col.child(
                                div()
                                    .text_xs()
                                    .text_color(NightPalette::text_secondary())
                                    .child(desc),
                            )
                        });

                    let card = div()
                        .id(("link-preview", mid as usize))
                        .mt(px(3.))
                        .px(px(9.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .bg(NightPalette::reply_bg())
                        .border_l_2()
                        .border_color(NightPalette::accent_text())
                        .cursor_pointer()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .on_click(cx.listener(move |this, _, _, _| {
                            this.send(GuiCommand::OpenUrl(lp_url.clone()));
                        }));

                    if lp.show_large_media {
                        b.child(card.child(text_col).when_some(thumb_path, |c, p| {
                            c.child(
                                img(p)
                                    .w_full()
                                    .max_h(px(190.))
                                    .rounded(px(6.))
                                    .object_fit(ObjectFit::Cover),
                            )
                        }))
                    } else {
                        b.child(
                            card.child(
                                div()
                                    .flex()
                                    .items_start()
                                    .gap(px(8.))
                                    .child(text_col)
                                    .when_some(thumb_path, |row, p| {
                                        row.child(
                                            img(p)
                                                .size(px(54.))
                                                .flex_shrink_0()
                                                .rounded(px(6.))
                                                .object_fit(ObjectFit::Cover),
                                        )
                                    }),
                            ),
                        )
                    }
                })
                .when_some(
                    first_link.filter(|_| msg.link_preview().is_none()),
                    |b, url| {
                        let short = if url.chars().count() > 48 {
                            format!("{}…", url.chars().take(48).collect::<String>())
                        } else {
                            url.clone()
                        };
                        b.child(
                            div()
                                .id(("msg-link", mid as usize))
                                .flex()
                                .items_center()
                                .gap(px(4.))
                                .text_xs()
                                .text_color(NightPalette::accent_text())
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, _| {
                                    this.send(GuiCommand::OpenUrl(url.clone()));
                                }))
                                .child(
                                    svg()
                                        .path("icons/link.svg")
                                        .size(px(13.))
                                        .text_color(NightPalette::accent_text()),
                                )
                                .child(short),
                        )
                    },
                )
                .when(!msg.reactions().is_empty(), |b| {
                    b.child(div().flex().flex_wrap().gap(px(4.)).children(
                        msg.reactions().iter().map(|r| {
                            div()
                                .px(px(7.))
                                .py(px(1.))
                                .rounded(px(10.))
                                .bg(if r.chosen {
                                    NightPalette::accent()
                                } else {
                                    NightPalette::surface_elevated()
                                })
                                .text_xs()
                                .text_color(NightPalette::text_primary())
                                .child(format!("{} {}", r.emoji, r.count))
                        }),
                    ))
                })
                .child(
                    div().flex().justify_end().child(
                        div()
                            .when(transparent_sticker, |el| {
                                el.px(px(7.))
                                    .py(px(1.))
                                    .rounded(px(10.))
                                    .bg(NightPalette::date_pill())
                            })
                            .text_xs()
                            .text_color(if transparent_sticker {
                                NightPalette::text_primary()
                            } else if is_outgoing {
                                NightPalette::meta_out()
                            } else {
                                NightPalette::meta_in()
                            })
                            .child(meta),
                    ),
                );

        // Full-width row supporting drag-to-multi-select and cursor-anchored right-click menu!
        div()
            .w_full()
            .px(px(16.))
            .pt(if is_grouped { px(2.) } else { px(7.) })
            .pb(px(1.))
            .when(is_selected, |row| row.bg(NightPalette::selection_overlay()))
            .flex()
            .items_center()
            .justify_between()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.context_menu = Some(ContextMenu::Message {
                        chat_id,
                        message_id: mid,
                        position: ev.position,
                    });
                    cx.notify();
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.context_menu = None;
                    if ev.modifiers.control || !this.selected_messages.is_empty() {
                        if !this.selected_messages.remove(&mid) {
                            this.selected_messages.insert(mid);
                        }
                        this.dragging_select = true;
                        this.drag_anchor_msg = Some(mid);
                        cx.notify();
                    } else {
                        this.drag_anchor_msg = Some(mid);
                    }
                }),
            )
            .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                if ev.pressed_button == Some(MouseButton::Left) {
                    if let Some(anchor) = this.drag_anchor_msg
                        && anchor != mid
                    {
                        this.dragging_select = true;
                        this.selected_messages.insert(anchor);
                        this.selected_messages.insert(mid);
                        cx.notify();
                    } else if this.dragging_select && this.selected_messages.insert(mid) {
                        cx.notify();
                    }
                }
            }))
            .child(
                div()
                    .w_full()
                    .flex()
                    .when(is_outgoing, |d| d.justify_end())
                    .when(!is_outgoing, |d| d.justify_start())
                    .child(bubble),
            )
    }

    fn render_composer(&mut self, chat_id: i64, cx: &mut Context<Self>) -> Div {
        let inline_panel = self.inline_query.as_ref().map(|iq| {
            let header_title = if iq.query.is_empty() {
                format!("@{}", iq.bot_username)
            } else {
                format!("@{} {}", iq.bot_username, iq.query)
            };
            let is_visual_grid = iq.response.as_ref().is_some_and(|resp| {
                resp.results.iter().any(|r| {
                    matches!(
                        r.kind,
                        InlineResultKind::Gif
                            | InlineResultKind::Photo
                            | InlineResultKind::Sticker
                            | InlineResultKind::Video
                    )
                })
            });

            let visual_tiles: Vec<_> = if is_visual_grid {
                iq.response
                    .as_ref()
                    .map(|resp| {
                        let query_id = resp.query_id;
                        resp.results
                            .iter()
                            .take(24)
                            .enumerate()
                            .map(|(i, res)| {
                                let result_id = res.id.clone();
                                let kind_label = res.kind.label();
                                let title = res.title.clone();
                                // Prefer playing animated WebP/GIF for GIF results, fallback to thumbnail.
                                let img_path = res
                                    .animation
                                    .as_ref()
                                    .and_then(|a| self.downloaded_files.get(&a.id).cloned())
                                    .or_else(|| {
                                        res.preview
                                            .as_ref()
                                            .and_then(|p| self.downloaded_files.get(&p.id).cloned())
                                    });
                                let has_img = img_path.is_some();
                                div()
                                    .id(("inline-tile", i))
                                    .size(px(104.))
                                    .rounded(px(8.))
                                    .overflow_hidden()
                                    .bg(NightPalette::surface_elevated())
                                    .border_1()
                                    .border_color(NightPalette::border())
                                    .hover(|s| s.border_color(NightPalette::accent()))
                                    .cursor_pointer()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let reply_to = this.reply_to.take().map(|(id, _)| id);
                                        let silent = this.send_silent;
                                        this.composer_input.update(cx, |inp, cx| inp.clear(cx));
                                        this.inline_query = None;
                                        this.send(GuiCommand::SendInlineResult {
                                            chat_id,
                                            query_id,
                                            result_id: result_id.clone(),
                                            reply_to,
                                            silent,
                                        });
                                        cx.notify();
                                    }))
                                    .when_some(img_path, |tile, p| {
                                        tile.child(
                                            img(p).size(px(104.)).object_fit(ObjectFit::Cover),
                                        )
                                    })
                                    .when(!has_img, |tile| {
                                        tile.p(px(6.))
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .justify_center()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(NightPalette::accent_text())
                                                    .child(kind_label),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_color(NightPalette::text_secondary())
                                                    .child(title),
                                            )
                                    })
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            let rows: Vec<_> = if !is_visual_grid {
                iq.response
                    .as_ref()
                    .map(|resp| {
                        let query_id = resp.query_id;
                        resp.results
                            .iter()
                            .take(12)
                            .enumerate()
                            .map(|(i, res)| {
                                let result_id = res.id.clone();
                                let kind_label = res.kind.label();
                                let title = res.title.clone();
                                let desc = res.description.clone();
                                div()
                                    .id(("inline-res", i))
                                    .px(px(12.))
                                    .py(px(7.))
                                    .rounded(px(6.))
                                    .hover(|s| s.bg(NightPalette::surface_hover()))
                                    .cursor_pointer()
                                    .flex()
                                    .flex_col()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let reply_to = this.reply_to.take().map(|(id, _)| id);
                                        let silent = this.send_silent;
                                        this.composer_input.update(cx, |inp, cx| inp.clear(cx));
                                        this.inline_query = None;
                                        this.send(GuiCommand::SendInlineResult {
                                            chat_id,
                                            query_id,
                                            result_id: result_id.clone(),
                                            reply_to,
                                            silent,
                                        });
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(NightPalette::text_primary())
                                            .child(format!("[{kind_label}] {title}")),
                                    )
                                    .when(!desc.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(NightPalette::text_secondary())
                                                .child(desc),
                                        )
                                    })
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            div()
                .bg(NightPalette::surface())
                .border_t_1()
                .border_color(NightPalette::border())
                .flex()
                .flex_col()
                .child(
                    div()
                        .px(px(12.))
                        .py(px(6.))
                        .border_b_1()
                        .border_color(NightPalette::border())
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(8.))
                                .child(
                                    div()
                                        .px(px(6.))
                                        .py(px(2.))
                                        .rounded(px(6.))
                                        .bg(NightPalette::surface_elevated())
                                        .text_xs()
                                        .text_color(NightPalette::accent_text())
                                        .child("INLINE BOT"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(NightPalette::text_primary())
                                        .child(header_title),
                                )
                                .when(iq.loading, |d| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .text_color(NightPalette::text_secondary())
                                            .child("Loading…"),
                                    )
                                }),
                        )
                        .child(icon_btn(
                            "inline-close",
                            "icons/close.svg",
                            false,
                            cx.listener(|this, _, _, cx| {
                                this.inline_query = None;
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .id("inline-results-scroll")
                        .max_h(px(if is_visual_grid { 232. } else { 180. }))
                        .overflow_y_scroll()
                        .p(px(6.))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .when_some(iq.error.clone(), |d, err| {
                            d.child(
                                div()
                                    .px(px(8.))
                                    .py(px(4.))
                                    .text_xs()
                                    .text_color(NightPalette::danger())
                                    .child(err),
                            )
                        })
                        .when(is_visual_grid, |d| {
                            d.child(div().flex().flex_wrap().gap(px(6.)).children(visual_tiles))
                        })
                        .when(!is_visual_grid, |d| d.children(rows)),
                )
        });

        let mode_banner = if let Some(eid) = self.editing_message_id {
            Some(
                div()
                    .px(px(14.))
                    .py(px(6.))
                    .bg(NightPalette::surface())
                    .border_t_1()
                    .border_color(NightPalette::border())
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(NightPalette::accent_text())
                            .child(format!("Editing message #{eid}")),
                    )
                    .child(icon_btn(
                        "cancel-edit",
                        "icons/close.svg",
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.editing_message_id = None;
                            this.composer_input.update(cx, |i, cx| i.clear(cx));
                            cx.notify();
                        }),
                    )),
            )
        } else {
            self.reply_to.as_ref().map(|(rid, prev)| {
                div()
                    .px(px(14.))
                    .py(px(6.))
                    .bg(NightPalette::surface())
                    .border_t_1()
                    .border_color(NightPalette::border())
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .text_xs()
                            .text_color(NightPalette::accent_text())
                            .child(format!("Replying to #{rid}: {prev}")),
                    )
                    .child(icon_btn(
                        "cancel-reply",
                        "icons/close.svg",
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.reply_to = None;
                            cx.notify();
                        }),
                    ))
            })
        };

        // Floating stickers popover anchored right above the smiley button!
        let sticker_btn = div()
            .relative()
            .child(icon_btn(
                "btn-stickers",
                "icons/emoji.svg",
                self.sticker_popover.open,
                cx.listener(|this, _, _, cx| {
                    if this.sticker_popover.open {
                        this.sticker_popover.open = false;
                    } else {
                        this.sticker_popover.open = true;
                        this.send(GuiCommand::LoadStickerSets);
                    }
                    cx.notify();
                }),
            ))
            .when(self.sticker_popover.open, |anchor_el| {
                let sets = self.sticker_popover.sets.clone();
                let active_set = self.sticker_popover.active_set.clone();
                anchor_el.child(
                    deferred(
                        anchored()
                            .anchor(Anchor::BottomRight)
                            .snap_to_window_with_margin(px(8.))
                            .child(
                                div()
                                    .w(px(320.))
                                    .h(px(340.))
                                    .mb(px(8.))
                                    .rounded(px(12.))
                                    .bg(NightPalette::surface())
                                    .border_1()
                                    .border_color(NightPalette::popover_border())
                                    .shadow_lg()
                                    .flex()
                                    .flex_col()
                                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                                        this.sticker_popover.open = false;
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .px(px(12.))
                                            .py(px(8.))
                                            .border_b_1()
                                            .border_color(NightPalette::border())
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(NightPalette::text_primary())
                                            .child(
                                                active_set
                                                    .as_ref()
                                                    .map(|s| s.title.clone())
                                                    .unwrap_or_else(|| "Stickers".to_owned()),
                                            ),
                                    )
                                    .child(
                                        div()
                                            .id("sticker-sets-bar")
                                            .px(px(8.))
                                            .py(px(4.))
                                            .border_b_1()
                                            .border_color(NightPalette::border())
                                            .flex()
                                            .gap(px(4.))
                                            .overflow_x_scroll()
                                            .children(sets.into_iter().map(|s| {
                                                let sid = s.id;
                                                let active = active_set
                                                    .as_ref()
                                                    .is_some_and(|a| a.id == sid);
                                                div()
                                                    .id(("sset", sid as usize))
                                                    .px(px(8.))
                                                    .py(px(3.))
                                                    .rounded(px(6.))
                                                    .bg(if active {
                                                        NightPalette::surface_elevated()
                                                    } else {
                                                        NightPalette::surface()
                                                    })
                                                    .hover(|st| {
                                                        st.bg(NightPalette::surface_hover())
                                                    })
                                                    .text_xs()
                                                    .text_color(if active {
                                                        NightPalette::accent_text()
                                                    } else {
                                                        NightPalette::text_secondary()
                                                    })
                                                    .cursor_pointer()
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        if let Some(cached) = this
                                                            .sticker_popover
                                                            .sets
                                                            .iter()
                                                            .find(|set| set.id == sid)
                                                            .filter(|set| !set.stickers.is_empty())
                                                            .cloned()
                                                        {
                                                            this.activate_sticker_set(cached);
                                                            cx.notify();
                                                        } else {
                                                            this.send(GuiCommand::LoadStickerSet(sid));
                                                        }
                                                    }))
                                                    .child(s.title)
                                            })),
                                    )
                                    .child(
                                        div()
                                            .id("sticker-grid")
                                            .flex_1()
                                            .overflow_y_scroll()
                                            .p(px(8.))
                                            .flex()
                                            .flex_wrap()
                                            .gap(px(6.))
                                            .children(
                                                active_set
                                                    .map(|set| {
                                                        set.stickers
                                                            .into_iter()
                                                            .map(|st| {
                                                                let path = st
                                                                    .preview
                                                                    .as_ref()
                                                                    .or(st.preview_fallback.as_ref())
                                                                    .and_then(|p| {
                                                                        self.downloaded_files
                                                                            .get(&p.id)
                                                                            .cloned()
                                                                    });
                                                                let has_img = path.is_some();
                                                                let emoji = st.emoji.clone();
                                                                let st_send = st.clone();
                                                                div()
                                                                    .id(("st", st.file_id as usize))
                                                                    .size(px(68.))
                                                                    .rounded(px(8.))
                                                                    .hover(|s| {
                                                                        s.bg(NightPalette::surface_hover())
                                                                    })
                                                                    .cursor_pointer()
                                                                    .flex()
                                                                    .items_center()
                                                                    .justify_center()
                                                                    .on_click(cx.listener(
                                                                        move |this, _, _, cx| {
                                                                            this.send(
                                                                                GuiCommand::SendSticker {
                                                                                    chat_id,
                                                                                    sticker: st_send.clone(),
                                                                                },
                                                                            );
                                                                            this.sticker_popover.open =
                                                                                false;
                                                                            cx.notify();
                                                                        },
                                                                    ))
                                                                    .when_some(path, |cell, p| {
                                                                        cell.child(
                                                                            img(p)
                                                                                .size(px(60.))
                                                                                .object_fit(
                                                                                    ObjectFit::Contain,
                                                                                ),
                                                                        )
                                                                    })
                                                                    .when(!has_img, |cell| {
                                                                        cell.text_2xl().child(emoji)
                                                                    })
                                                            })
                                                            .collect::<Vec<_>>()
                                                    })
                                                    .unwrap_or_default(),
                                            ),
                                    ),
                            ),
                    )
                    .priority(2),
                )
            });

        div()
            .flex()
            .flex_col()
            .children(inline_panel)
            .children(mode_banner)
            .child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .bg(NightPalette::surface())
                    .border_t_1()
                    .border_color(NightPalette::border())
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(icon_btn(
                        "btn-attach",
                        "icons/attach.svg",
                        false,
                        cx.listener(|this, _, _, _| {
                            this.send(GuiCommand::PickFiles);
                        }),
                    ))
                    .child(icon_btn(
                        "btn-paste",
                        "icons/paste.svg",
                        false,
                        cx.listener(|this, _, _, _| {
                            this.send(GuiCommand::PasteAttachment);
                        }),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .px(px(8.))
                            .py(px(6.))
                            .text_sm()
                            .child(self.composer_input.clone()),
                    )
                    .child(sticker_btn)
                    .child(icon_btn(
                        "btn-silent",
                        if self.send_silent {
                            "icons/bell_off.svg"
                        } else {
                            "icons/bell.svg"
                        },
                        self.send_silent,
                        cx.listener(|this, _, _, cx| {
                            this.send_silent = !this.send_silent;
                            cx.notify();
                        }),
                    ))
                    .child(
                        div()
                            .id("btn-send")
                            .size(px(34.))
                            .rounded_full()
                            .hover(|s| s.bg(NightPalette::surface_elevated()))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.send_composer_message(cx);
                            }))
                            .child(
                                svg()
                                    .path("icons/send.svg")
                                    .size(px(20.))
                                    .text_color(NightPalette::accent_text()),
                            ),
                    ),
            )
    }

    fn render_context_menu(&mut self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let menu = self.context_menu.clone()?;
        let (position, content) = match menu {
            ContextMenu::Chat { chat_id, position } => {
                let st = self.store.chat_state(chat_id);
                let pin_lbl = if st.as_ref().is_some_and(|s| s.is_pinned) {
                    "Unpin chat"
                } else {
                    "Pin chat"
                };
                let mute_lbl = if st.as_ref().is_some_and(|s| s.is_muted) {
                    "Unmute notifications"
                } else {
                    "Mute notifications"
                };
                let arch_lbl = if st.as_ref().is_some_and(|s| s.is_archived) {
                    "Unarchive"
                } else {
                    "Archive"
                };
                let read_lbl = if st.as_ref().is_some_and(|s| s.is_unread) {
                    "Mark as read"
                } else {
                    "Mark as unread"
                };
                let block_lbl = if st.as_ref().is_some_and(|s| s.is_blocked) {
                    "Unblock"
                } else {
                    "Block user"
                };

                let body = div()
                    .w(px(210.))
                    .py(px(5.))
                    .rounded(px(10.))
                    .bg(NightPalette::surface())
                    .border_1()
                    .border_color(NightPalette::popover_border())
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .child(ctx_item(
                        "ctx-pin",
                        pin_lbl,
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.send(GuiCommand::TogglePinChat(chat_id));
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "ctx-mute",
                        mute_lbl,
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.send(GuiCommand::ToggleMute(chat_id));
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "ctx-arch",
                        arch_lbl,
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.send(GuiCommand::ToggleArchive(chat_id));
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "ctx-read",
                        read_lbl,
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.send(GuiCommand::ToggleRead(chat_id));
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "ctx-prof",
                        "View profile",
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.context_menu = None;
                            this.open_profile(chat_id, cx);
                        }),
                    ))
                    .child(div().h(px(1.)).my(px(4.)).bg(NightPalette::border()))
                    .child(ctx_item(
                        "ctx-clr",
                        "Clear history",
                        true,
                        cx.listener(move |this, _, _, cx| {
                            this.send(GuiCommand::ClearHistory {
                                chat_id,
                                for_everyone: false,
                            });
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "ctx-blk",
                        block_lbl,
                        true,
                        cx.listener(move |this, _, _, cx| {
                            this.send(GuiCommand::ToggleBlock(chat_id));
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "ctx-leave",
                        "Delete & leave chat",
                        true,
                        cx.listener(move |this, _, _, cx| {
                            this.send(GuiCommand::LeaveChat(chat_id));
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ));
                (position, body)
            }
            ContextMenu::Message {
                chat_id,
                message_id,
                position,
            } => {
                let msg = self
                    .cached_message_index
                    .get(&message_id)
                    .and_then(|&i| self.cached_messages.get(i))
                    .cloned();
                let is_pinned = msg.as_ref().is_some_and(MessageEntry::is_pinned);
                let has_media = msg.as_ref().and_then(MessageEntry::media).is_some();
                let preview_text = msg
                    .as_ref()
                    .map(|m| m.pinned_strip_preview(40))
                    .unwrap_or_default();
                let full_text = msg
                    .as_ref()
                    .map(MessageEntry::message_content_to_string)
                    .unwrap_or_default();

                let quick_emojis = ["👍", "❤️", "🔥", "🎉", "😂"];
                let reaction_strip = div()
                    .px(px(8.))
                    .py(px(5.))
                    .border_b_1()
                    .border_color(NightPalette::border())
                    .flex()
                    .items_center()
                    .justify_between()
                    .children(quick_emojis.into_iter().enumerate().map(|(i, emoji)| {
                        div()
                            .id(("qreact", i))
                            .size(px(30.))
                            .rounded_full()
                            .hover(|s| s.bg(NightPalette::surface_elevated()))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.send(GuiCommand::SetReaction {
                                    chat_id,
                                    message_id,
                                    emoji: emoji.to_owned(),
                                });
                                this.context_menu = None;
                                cx.notify();
                            }))
                            .child(emoji)
                    }));

                let body = div()
                    .w(px(210.))
                    .py(px(4.))
                    .rounded(px(10.))
                    .bg(NightPalette::surface())
                    .border_1()
                    .border_color(NightPalette::popover_border())
                    .shadow_lg()
                    .flex()
                    .flex_col()
                    .child(reaction_strip)
                    .child(ctx_item(
                        "m-reply",
                        "Reply",
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.reply_to = Some((message_id, preview_text.clone()));
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "m-edit",
                        "Edit",
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.editing_message_id = Some(message_id);
                            this.composer_input
                                .update(cx, |inp, cx| inp.set_value(full_text.clone(), cx));
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "m-fwd",
                        "Forward",
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.overlay = ActiveOverlay::ForwardPicker {
                                from_chat_id: chat_id,
                                message_ids: vec![message_id],
                            };
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "m-pin",
                        if is_pinned { "Unpin" } else { "Pin" },
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.send(GuiCommand::PinMessage {
                                chat_id,
                                message_id,
                                pin: !is_pinned,
                            });
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "m-sel",
                        "Select",
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.selected_messages.insert(message_id);
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "m-link",
                        "Copy message link",
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.send(GuiCommand::CopyMessageLink {
                                chat_id,
                                message_id,
                            });
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .when(has_media, |m| {
                        m.child(ctx_item(
                            "m-open",
                            "Open media",
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.send(GuiCommand::OpenMedia(message_id));
                                this.context_menu = None;
                                cx.notify();
                            }),
                        ))
                        .child(ctx_item(
                            "m-save",
                            "Save media",
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.send(GuiCommand::SaveMedia(message_id));
                                this.context_menu = None;
                                cx.notify();
                            }),
                        ))
                    })
                    .child(div().h(px(1.)).my(px(4.)).bg(NightPalette::border()))
                    .child(ctx_item(
                        "m-del-me",
                        "Delete for me",
                        true,
                        cx.listener(move |this, _, _, cx| {
                            this.send(GuiCommand::DeleteMessages {
                                chat_id,
                                message_ids: vec![message_id],
                                revoke: false,
                            });
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
                    .child(ctx_item(
                        "m-del-all",
                        "Delete for everyone",
                        true,
                        cx.listener(move |this, _, _, cx| {
                            this.send(GuiCommand::DeleteMessages {
                                chat_id,
                                message_ids: vec![message_id],
                                revoke: true,
                            });
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ));
                (position, body)
            }
        };

        Some(
            deferred(
                anchored()
                    .position(position)
                    .snap_to_window_with_margin(px(8.))
                    .child(content.on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.context_menu = None;
                        cx.notify();
                    }))),
            )
            .priority(3)
            .into_any_element(),
        )
    }

    fn render_overlay_drawer(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let (title, body): (&str, Div) = match self.overlay.clone() {
            ActiveOverlay::None => return None,
            ActiveOverlay::MainMenu => (
                "Menu",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(drawer_row(
                        "Find @username",
                        "Open public chat or user",
                        cx.listener(|this, _, _, cx| {
                            this.overlay_input.update(cx, |i, cx| i.clear(cx));
                            this.overlay = ActiveOverlay::FindUsername;
                            cx.notify();
                        }),
                    ))
                    .child(drawer_row(
                        "Active sessions",
                        "View and terminate devices",
                        cx.listener(|this, _, _, cx| {
                            this.send(GuiCommand::LoadSessions);
                            this.overlay = ActiveOverlay::Sessions {
                                sessions: Vec::new(),
                            };
                            cx.notify();
                        }),
                    ))
                    .child(drawer_row(
                        "Storage & cache",
                        "Inspect and clear TDLib cache",
                        cx.listener(|this, _, _, cx| {
                            this.send(GuiCommand::LoadStorage);
                            this.overlay = ActiveOverlay::Storage { usage: None };
                            cx.notify();
                        }),
                    ))
                    .child(drawer_row(
                        "Downloads",
                        "Active and recent file transfers",
                        cx.listener(|this, _, _, cx| {
                            this.overlay = ActiveOverlay::Downloads;
                            cx.notify();
                        }),
                    ))
                    .child(drawer_row(
                        "Blocked users",
                        "Manage blocked senders",
                        cx.listener(|this, _, _, cx| {
                            this.send(GuiCommand::LoadBlocked);
                            this.overlay = ActiveOverlay::BlockedList {
                                blocked: Vec::new(),
                            };
                            cx.notify();
                        }),
                    ))
                    .child(drawer_row(
                        "Privacy & security",
                        "Read dates and privacy rules",
                        cx.listener(|this, _, _, cx| {
                            this.send(GuiCommand::LoadPrivacy);
                            this.overlay = ActiveOverlay::PrivacySettings { settings: None };
                            cx.notify();
                        }),
                    ))
                    .child(drawer_row(
                        "Notifications",
                        "Configure desktop alerts",
                        cx.listener(|this, _, _, cx| {
                            this.send(GuiCommand::LoadNotificationSettings(None));
                            this.overlay = ActiveOverlay::NotificationSettings { settings: None };
                            cx.notify();
                        }),
                    )),
            ),
            ActiveOverlay::FindUsername => (
                "Find @username",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(10.))
                    .child(
                        div()
                            .px(px(10.))
                            .py(px(7.))
                            .rounded(px(8.))
                            .bg(NightPalette::surface_elevated())
                            .text_sm()
                            .child(self.overlay_input.clone()),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(NightPalette::text_secondary())
                            .child("Press Enter to open chat"),
                    ),
            ),
            ActiveOverlay::SearchMessages { results } => (
                "Search messages",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .px(px(10.))
                            .py(px(7.))
                            .rounded(px(8.))
                            .bg(NightPalette::surface_elevated())
                            .text_sm()
                            .child(self.overlay_input.clone()),
                    )
                    .children(results.into_iter().map(|m| {
                        drawer_row(
                            m.pinned_strip_preview(60),
                            format_short_timestamp(m.timestamp()),
                            cx.listener(|_, _, _, _| {}),
                        )
                    })),
            ),
            ActiveOverlay::PinnedMessages { messages } => (
                "Pinned messages",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .children(messages.into_iter().map(|m| {
                        drawer_row(
                            m.pinned_strip_preview(70),
                            format_short_timestamp(m.timestamp()),
                            cx.listener(|_, _, _, _| {}),
                        )
                    })),
            ),
            ActiveOverlay::Profile {
                chat_id,
                active_tab,
                items,
                loading,
            } => {
                let prof = self.store.profile(chat_id);
                let display_name = prof
                    .as_ref()
                    .map(|p| p.name.clone())
                    .filter(|n| !n.is_empty())
                    .unwrap_or_else(|| format!("Chat #{chat_id}"));
                let status_line = prof.as_ref().map(|p| p.status.clone()).unwrap_or_default();
                let bio = prof.as_ref().map(|p| p.bio.clone()).unwrap_or_default();
                let username = prof
                    .as_ref()
                    .and_then(|p| p.usernames.first().cloned())
                    .unwrap_or_default();
                let avatar_path = self
                    .cached_chats
                    .iter()
                    .find(|c| c.chat_id == chat_id)
                    .and_then(|c| c.photo.as_ref())
                    .and_then(|p| self.downloaded_files.get(&p.id).cloned());

                let profile_header = div()
                    .pb(px(10.))
                    .border_b_1()
                    .border_color(NightPalette::border())
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(12.))
                            .child(if let Some(av) = avatar_path {
                                div()
                                    .size(px(52.))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .overflow_hidden()
                                    .child(
                                        img(av)
                                            .size(px(52.))
                                            .rounded_full()
                                            .object_fit(ObjectFit::Cover),
                                    )
                            } else {
                                div()
                                    .size(px(52.))
                                    .flex_shrink_0()
                                    .rounded_full()
                                    .bg(avatar_color(chat_id))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_base()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .child(initials_of(&display_name))
                            })
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .gap(px(2.))
                                    .child(
                                        div()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_sm()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(NightPalette::text_primary())
                                            .child(display_name),
                                    )
                                    .when(!status_line.is_empty(), |col| {
                                        col.child(
                                            div()
                                                .text_xs()
                                                .text_color(NightPalette::text_secondary())
                                                .child(status_line),
                                        )
                                    }),
                            ),
                    )
                    .when(!username.is_empty(), |col| {
                        col.child(
                            div()
                                .text_xs()
                                .text_color(NightPalette::accent_text())
                                .child(format!("@{username}")),
                        )
                    })
                    .when(!bio.is_empty(), |col| {
                        col.child(
                            div()
                                .text_xs()
                                .text_color(NightPalette::text_primary())
                                .child(bio),
                        )
                    });

                let tab_bar = div()
                    .id("shared-media-tabs")
                    .py(px(6.))
                    .border_b_1()
                    .border_color(NightPalette::border())
                    .flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .children(SharedMediaFilter::ALL.into_iter().map(|tab| {
                        let selected = tab == active_tab;
                        div()
                            .id(("sm-tab", tab as usize))
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(if selected {
                                NightPalette::surface_selected()
                            } else {
                                NightPalette::surface_elevated()
                            })
                            .hover(|s| s.bg(NightPalette::surface_hover()))
                            .text_xs()
                            .font_weight(if selected {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::NORMAL
                            })
                            .text_color(if selected {
                                rgb(0xFFFFFF)
                            } else {
                                NightPalette::text_secondary()
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.overlay = ActiveOverlay::Profile {
                                    chat_id,
                                    active_tab: tab,
                                    items: Vec::new(),
                                    loading: true,
                                };
                                this.send(GuiCommand::LoadSharedMedia {
                                    chat_id,
                                    filter: tab,
                                    from_message_id: 0,
                                });
                                cx.notify();
                            }))
                            .child(tab.label())
                    }));

                let last_id = items.last().map(MessageEntry::id).unwrap_or(0);
                let can_load_more = items.len() >= 50 && !loading && last_id != 0;
                let is_grid = matches!(
                    active_tab,
                    SharedMediaFilter::Photos | SharedMediaFilter::Videos | SharedMediaFilter::Gifs
                );

                let content = if loading && items.is_empty() {
                    div()
                        .py(px(18.))
                        .text_xs()
                        .text_color(NightPalette::text_secondary())
                        .child("Loading…")
                } else if items.is_empty() {
                    div()
                        .py(px(18.))
                        .text_xs()
                        .text_color(NightPalette::text_secondary())
                        .child(format!(
                            "No shared {} yet",
                            active_tab.label().to_lowercase()
                        ))
                } else if is_grid {
                    div().pt(px(8.)).flex().flex_wrap().gap(px(5.)).children(
                        items.into_iter().enumerate().map(|(i, m)| {
                            let media = m.media().cloned();
                            let path = media.as_ref().and_then(|md| {
                                if md.kind == MediaKind::Animation
                                    && let Some(anim) = self.downloaded_files.get(&md.file.id)
                                {
                                    return Some(anim.clone());
                                }
                                md.inline_preview()
                                    .and_then(|p| self.downloaded_files.get(&p.id).cloned())
                            });
                            let has_img = path.is_some();
                            let kind_lbl =
                                media.as_ref().map(|md| md.kind.label()).unwrap_or("Media");
                            let is_anim = media
                                .as_ref()
                                .is_some_and(|md| md.kind == MediaKind::Animation);
                            div()
                                .id(("sm-tile", i))
                                .size(px(90.))
                                .rounded(px(6.))
                                .overflow_hidden()
                                .bg(NightPalette::surface_elevated())
                                .border_1()
                                .border_color(NightPalette::border())
                                .hover(|s| s.border_color(NightPalette::accent()))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(cx.listener(move |this, _, _, _| {
                                    if !is_anim && let Some(ref md) = media {
                                        this.send(GuiCommand::OpenMediaItem(md.clone()));
                                    }
                                }))
                                .when_some(path, |tile, p| {
                                    tile.child(img(p).size(px(90.)).object_fit(ObjectFit::Cover))
                                })
                                .when(!has_img, |tile| {
                                    tile.text_xs()
                                        .text_color(NightPalette::text_secondary())
                                        .child(kind_lbl)
                                })
                        }),
                    )
                } else {
                    div().pt(px(6.)).flex().flex_col().gap(px(4.)).children(
                        items.into_iter().enumerate().map(|(i, m)| {
                            let ts = format_short_timestamp(m.timestamp());
                            if active_tab == SharedMediaFilter::Links {
                                let url = m
                                    .link_preview()
                                    .map(|lp| lp.url.clone())
                                    .or_else(|| m.links().into_iter().next())
                                    .unwrap_or_default();
                                let title = m
                                    .link_preview()
                                    .map(|lp| {
                                        if !lp.title.is_empty() {
                                            lp.title.clone()
                                        } else if !lp.site_name.is_empty() {
                                            lp.site_name.clone()
                                        } else {
                                            lp.url.clone()
                                        }
                                    })
                                    .unwrap_or_else(|| m.pinned_strip_preview(56));
                                let sub = if url.is_empty() {
                                    ts
                                } else {
                                    format!("{ts} · {url}")
                                };
                                drawer_row(
                                    format!("{title} "),
                                    sub,
                                    cx.listener(move |this, _, _, _| {
                                        if !url.is_empty() {
                                            this.send(GuiCommand::OpenUrl(url.clone()));
                                        }
                                    }),
                                )
                                .into_any_element()
                            } else {
                                let media = m.media().cloned();
                                let title = media
                                    .as_ref()
                                    .map(tgrs_core::model::Media::suggested_file_name)
                                    .unwrap_or_else(|| m.pinned_strip_preview(48));
                                let size_str = media
                                    .as_ref()
                                    .map(|md| format_size(md.file.size))
                                    .unwrap_or_default();
                                let sub = format!("{size_str} · {ts}");
                                let _ = i;
                                drawer_row(
                                    title,
                                    sub,
                                    cx.listener(move |this, _, _, _| {
                                        if let Some(ref md) = media {
                                            this.send(GuiCommand::OpenMediaItem(md.clone()));
                                        }
                                    }),
                                )
                                .into_any_element()
                            }
                        }),
                    )
                };

                (
                    "Chat Info",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(profile_header)
                        .child(tab_bar)
                        .child(content)
                        .when(can_load_more, |col| {
                            col.child(
                                div()
                                    .id("sm-load-more")
                                    .mt(px(8.))
                                    .py(px(6.))
                                    .rounded(px(6.))
                                    .bg(NightPalette::surface_elevated())
                                    .hover(|s| s.bg(NightPalette::surface_hover()))
                                    .cursor_pointer()
                                    .flex()
                                    .justify_center()
                                    .text_xs()
                                    .text_color(NightPalette::accent_text())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        if let ActiveOverlay::Profile {
                                            ref mut loading, ..
                                        } = this.overlay
                                        {
                                            *loading = true;
                                        }
                                        this.send(GuiCommand::LoadSharedMedia {
                                            chat_id,
                                            filter: active_tab,
                                            from_message_id: last_id,
                                        });
                                        cx.notify();
                                    }))
                                    .child("Load more"),
                            )
                        }),
                )
            }
            ActiveOverlay::ForwardPicker {
                from_chat_id,
                message_ids,
            } => (
                "Forward to…",
                div().flex().flex_col().gap(px(4.)).children(
                    self.cached_chats.clone().into_iter().take(40).map(|c| {
                        let to_cid = c.chat_id;
                        let mids = message_ids.clone();
                        drawer_row(
                            c.chat_name,
                            format!("Chat #{to_cid}"),
                            cx.listener(move |this, _, _, cx| {
                                this.send(GuiCommand::ForwardMessages {
                                    from_chat_id,
                                    to_chat_id: to_cid,
                                    message_ids: mids.clone(),
                                });
                                this.overlay = ActiveOverlay::None;
                                cx.notify();
                            }),
                        )
                    }),
                ),
            ),
            ActiveOverlay::SendAsPrompt { paths } => {
                let p1 = paths.clone();
                let p2 = paths;
                (
                    "Send media",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(drawer_row(
                            "Send as compressed photo",
                            "Fast inline preview",
                            cx.listener(move |this, _, _, cx| {
                                this.send(GuiCommand::SendFiles {
                                    paths: p1.clone(),
                                    send_as: SendAs::Photos,
                                });
                                this.overlay = ActiveOverlay::None;
                                cx.notify();
                            }),
                        ))
                        .child(drawer_row(
                            "Send as original file",
                            "No compression",
                            cx.listener(move |this, _, _, cx| {
                                this.send(GuiCommand::SendFiles {
                                    paths: p2.clone(),
                                    send_as: SendAs::Files,
                                });
                                this.overlay = ActiveOverlay::None;
                                cx.notify();
                            }),
                        )),
                )
            }
            ActiveOverlay::Sessions { sessions } => (
                "Active sessions",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(drawer_row(
                        "Terminate all other sessions",
                        "Log out all other devices",
                        cx.listener(|this, _, _, _| {
                            this.send(GuiCommand::TerminateAllOtherSessions);
                        }),
                    ))
                    .children(sessions.into_iter().map(|s| {
                        let id = s.id;
                        let is_cur = s.is_current;
                        drawer_row(
                            format!("{} · {}", s.application, s.device),
                            format!(
                                "{} · {}",
                                s.location,
                                if is_cur { "current" } else { &s.last_active }
                            ),
                            cx.listener(move |this, _, _, _| {
                                if !is_cur {
                                    this.send(GuiCommand::TerminateSession(id));
                                }
                            }),
                        )
                    })),
            ),
            ActiveOverlay::Storage { usage } => (
                "Storage & cache",
                match usage {
                    None => div()
                        .text_sm()
                        .text_color(NightPalette::text_secondary())
                        .child("Loading…"),
                    Some(u) => div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(drawer_row(
                            format!("Clear all cache ({})", format_size(u.files_size)),
                            format!("{} cached files", u.file_count),
                            cx.listener(|this, _, _, _| {
                                this.send(GuiCommand::ClearCache(None));
                            }),
                        ))
                        .children(u.chats.into_iter().map(|c| {
                            let cid = c.chat_id;
                            drawer_row(
                                c.title,
                                format!("{} ({} files)", format_size(c.size), c.count),
                                cx.listener(move |this, _, _, _| {
                                    this.send(GuiCommand::ClearCache(Some(cid)));
                                }),
                            )
                        })),
                },
            ),
            ActiveOverlay::Downloads => {
                let transfers = self.store.transfers();
                (
                    "Downloads",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .when(transfers.is_empty(), |d| {
                            d.child(
                                div()
                                    .text_xs()
                                    .text_color(NightPalette::text_secondary())
                                    .child("No active transfers"),
                            )
                        })
                        .children(transfers.into_iter().map(|t| {
                            let fid = t.file_id;
                            drawer_row(
                                t.name,
                                format!("{:?}", t.state),
                                cx.listener(move |this, _, _, _| {
                                    this.send(GuiCommand::ToggleTransfer(fid));
                                }),
                            )
                        })),
                )
            }
            ActiveOverlay::BlockedList { blocked } => (
                "Blocked users",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(blocked.into_iter().map(|b| {
                        let sender = b.sender;
                        drawer_row(
                            b.name,
                            "Click to unblock",
                            cx.listener(move |this, _, _, _| {
                                this.send(GuiCommand::UnblockSender(sender));
                            }),
                        )
                    })),
            ),
            ActiveOverlay::PrivacySettings { settings } => (
                "Privacy & security",
                match settings {
                    None => div()
                        .text_sm()
                        .text_color(NightPalette::text_secondary())
                        .child("Loading…"),
                    Some(ps) => {
                        let show_read = ps.show_read_date;
                        div()
                            .flex()
                            .flex_col()
                            .gap(px(6.))
                            .child(drawer_row(
                                format!("Show read date: {}", if show_read { "On" } else { "Off" }),
                                "Click to toggle",
                                cx.listener(move |this, _, _, _| {
                                    this.send(GuiCommand::SetShowReadDate(!show_read));
                                }),
                            ))
                            .children(ps.rules.into_iter().map(|(setting, rules)| {
                                drawer_row(
                                    format!("{setting:?}"),
                                    format!("{:?}", rules.audience),
                                    cx.listener(move |this, _, _, _| {
                                        let next = cycle_privacy_rules(setting, rules.clone());
                                        this.send(GuiCommand::SetPrivacyRules(setting, next));
                                    }),
                                )
                            }))
                    }
                },
            ),
            ActiveOverlay::NotificationSettings { settings } => (
                "Notifications",
                match settings {
                    None => div()
                        .text_sm()
                        .text_color(NightPalette::text_secondary())
                        .child("Loading…"),
                    Some(ns) => div().flex().flex_col().gap(px(6.)).children(
                        NOTIFICATION_SCOPES.into_iter().map(|scope| {
                            let alerts = ns
                                .scopes
                                .iter()
                                .find(|s| s.scope == scope)
                                .is_some_and(|s| s.alerts);
                            drawer_row(
                                format!("{scope:?}"),
                                format!("Alerts: {}", if alerts { "On" } else { "Off" }),
                                cx.listener(move |this, _, _, _| {
                                    this.send(GuiCommand::SetNotificationOption(
                                        NotificationTarget::Scope(scope),
                                        NotificationOption::Alerts,
                                        !alerts,
                                    ));
                                }),
                            )
                        }),
                    ),
                },
            ),
        };

        Some(
            div()
                .w(px(340.))
                .flex_shrink_0()
                .h_full()
                .bg(NightPalette::surface())
                .border_l_1()
                .border_color(NightPalette::border())
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(56.))
                        .px(px(14.))
                        .border_b_1()
                        .border_color(NightPalette::border())
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(NightPalette::text_primary())
                                .child(title),
                        )
                        .child(icon_btn(
                            "drawer-close",
                            "icons/close.svg",
                            false,
                            cx.listener(|this, _, _, cx| {
                                this.overlay = ActiveOverlay::None;
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .id("drawer-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .p(px(12.))
                        .child(body),
                ),
        )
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

fn icon_btn(
    id: &'static str,
    icon_path: &'static str,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .size(px(34.))
        .rounded_full()
        .when(active, |d| d.bg(NightPalette::surface_elevated()))
        .hover(|s| s.bg(NightPalette::surface_elevated()))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .on_click(on_click)
        .child(svg().path(icon_path).size(px(20.)).text_color(if active {
            NightPalette::accent_text()
        } else {
            NightPalette::text_secondary()
        }))
}

fn folder_tab_el(
    id: &'static str,
    label: &'static str,
    active: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px(px(10.))
        .pt(px(6.))
        .pb(px(6.))
        .rounded_t(px(6.))
        .hover(|s| s.bg(NightPalette::surface_hover()))
        .cursor_pointer()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(5.))
        .on_click(on_click)
        .child(
            div()
                .text_xs()
                .font_weight(if active {
                    gpui::FontWeight::SEMIBOLD
                } else {
                    gpui::FontWeight::MEDIUM
                })
                .text_color(if active {
                    NightPalette::accent_text()
                } else {
                    NightPalette::text_secondary()
                })
                .child(label),
        )
        .child(div().w_full().h(px(2.)).rounded(px(1.)).bg(if active {
            NightPalette::accent()
        } else {
            gpui::rgba(0x00000000)
        }))
}

fn ctx_item(
    id: &'static str,
    label: &'static str,
    danger: bool,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(id)
        .px(px(14.))
        .py(px(7.))
        .hover(|s| s.bg(NightPalette::surface_hover()))
        .cursor_pointer()
        .text_sm()
        .text_color(if danger {
            NightPalette::danger()
        } else {
            NightPalette::text_primary()
        })
        .on_click(on_click)
        .child(label)
}

fn drawer_row(
    primary: impl Into<SharedString>,
    secondary: impl Into<SharedString>,
    on_click: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let p: SharedString = primary.into();
    let s: SharedString = secondary.into();
    div()
        .id(p.clone())
        .px(px(12.))
        .py(px(9.))
        .rounded(px(8.))
        .hover(|st| st.bg(NightPalette::surface_hover()))
        .cursor_pointer()
        .flex()
        .flex_col()
        .gap(px(2.))
        .on_click(on_click)
        .child(
            div()
                .text_sm()
                .text_color(NightPalette::text_primary())
                .child(p),
        )
        .child(
            div()
                .text_xs()
                .text_color(NightPalette::text_secondary())
                .child(s),
        )
}

fn local_day_label(unix_secs: i32) -> String {
    tgrs_core::model::local_time(unix_secs)
        .strftime("%b %d")
        .to_string()
}

fn fit_media_box(w: i32, h: i32, is_sticker: bool) -> (f32, f32) {
    let (max_w, max_h) = if is_sticker {
        (180.0_f32, 180.0_f32)
    } else {
        (340.0_f32, 280.0_f32)
    };
    if w <= 0 || h <= 0 {
        return if is_sticker {
            (160.0, 160.0)
        } else {
            (260.0, 190.0)
        };
    }
    let wf = w as f32;
    let hf = h as f32;
    let scale = (max_w / wf).min(max_h / hf).min(1.0);
    ((wf * scale).max(64.0), (hf * scale).max(64.0))
}

fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
}

fn cycle_privacy_rules(_setting: PrivacySetting, mut rules: PrivacyRules) -> PrivacyRules {
    use tgrs_core::model::Audience;
    rules.audience = match rules.audience {
        Audience::Everybody => Audience::Contacts,
        Audience::Contacts => Audience::Nobody,
        Audience::Nobody => Audience::Everybody,
    };
    rules
}
