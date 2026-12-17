//! Backend event handling, cache refreshes, media prefetching, and action dispatch.

use std::sync::Arc;

use gpui::{Context, Image, ImageFormat};
use tgrs_core::model::{
    InlineResultKind, MediaKind, MessageEntry, SharedMediaFilter, StickerSetEntry, TdMessageSender,
    parse_inline_bot_query,
};

use crate::{
    app::{TelegramApp, helpers::*},
    state::{
        ActiveOverlay, AuthAnswer, AuthPrompt, GuiCommand, GuiEvent, InlineQueryState, TimelineRow,
    },
};

impl TelegramApp {
    pub(crate) fn submit_auth(&mut self, cx: &mut Context<Self>) {
        let primary = self.auth_input.read(cx).value().trim().to_owned();
        let secondary = self.auth_input_secondary.read(cx).value().trim().to_owned();
        let answer = match self.auth {
            AuthPrompt::Login => AuthAnswer::Phone(primary),
            AuthPrompt::Registration => AuthAnswer::Registration(primary, secondary),
            _ => AuthAnswer::Text(primary),
        };
        self.send(GuiCommand::Auth(answer));
    }

    pub(crate) fn update_inline_query(&mut self, text: &str, cx: &mut Context<Self>) {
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

    pub(crate) fn send_composer_message(&mut self, cx: &mut Context<Self>) {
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

    pub(crate) fn open_chat(&mut self, cid: i64, cx: &mut Context<Self>) {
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
        self.pinned_index = 0;
        self.reply_returns.clear();
        self.revealed_spoilers.clear();
        self.context_menu = None;
        self.sticker_popover.open = false;
        self.forum_sidebar_chat_id = self.store.is_forum(cid).then_some(cid);
        self.evict_chat_media_caches();
        self.timeline_list.reset(0);
        self.send(GuiCommand::OpenChat(cid));
        cx.notify();
    }

    /// Releases per-chat minithumbnails and trims oversized file-path maps when
    /// switching chats so RAM does not grow unboundedly across a long session.
    pub(crate) fn evict_chat_media_caches(&mut self) {
        self.minithumbnails.clear();
        self.minithumbnails.shrink_to_fit();
        let max_files = if self.settings.app.low_memory {
            48
        } else {
            128
        };
        if self.downloaded_files.len() > max_files {
            let avatar_ids: std::collections::HashSet<i32> = self
                .cached_chats
                .iter()
                .filter_map(|c| c.photo.as_ref().map(|p| p.id))
                .collect();
            self.downloaded_files
                .retain(|id, _| avatar_ids.contains(id));
            self.downloaded_files.shrink_to_fit();
            self.requested_files.retain(|id| avatar_ids.contains(id));
            self.requested_files.shrink_to_fit();
        }
    }

    pub(crate) fn open_profile(&mut self, chat_id: i64, cx: &mut Context<Self>) {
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

    pub(crate) fn refresh_sidebar_cache(&mut self, cx: &mut Context<Self>) {
        let filter = self
            .search_input
            .read(cx)
            .value()
            .trim()
            .to_ascii_lowercase();
        let chats = if self.active_folder == tgrs_core::model::ChatFolderFilter::Archived {
            self.store.archived_chat_list()
        } else {
            self.store
                .chat_list()
                .into_iter()
                .filter(|c| self.active_folder.matches(c))
                .collect()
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
        let avatar_limit = if self.settings.app.low_memory { 16 } else { 32 };
        let to_fetch: Vec<(i32, String)> = self
            .cached_chats
            .iter()
            .take(avatar_limit)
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

    pub(crate) fn refresh_timeline_cache(&mut self) {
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
        let me_id = self.store.me();
        let last_read_inbox = self.store.open_chat_last_read_inbox();
        let unread_incoming_total = if last_read_inbox > 0 {
            messages
                .iter()
                .filter(|m| {
                    m.id() > last_read_inbox
                        && !matches!(m.sender(), TdMessageSender::User(uid) if uid == me_id)
                })
                .count()
        } else {
            0
        };
        let mut unread_divider_inserted = false;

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
                prev_day = Some(day.clone());
            }
            let sender = m.sender();
            let is_outgoing = matches!(sender, TdMessageSender::User(uid) if uid == me_id);
            if !unread_divider_inserted
                && unread_incoming_total > 0
                && !is_outgoing
                && m.id() > last_read_inbox
            {
                rows.push(TimelineRow::UnreadDivider(unread_incoming_total));
                unread_divider_inserted = true;
            }
            let is_grouped = !new_day
                && prev_sender == Some(sender)
                && prev_ts.is_some_and(|t| (m.timestamp() - t).abs() <= 600);
            let is_last_in_group = messages.get(idx + 1).is_none_or(|next| {
                next.sender() != sender
                    || (next.timestamp() - m.timestamp()).abs() > 600
                    || local_day_label(next.timestamp()) != day
            });
            rows.push(TimelineRow::Message {
                msg_index: idx,
                is_grouped,
                is_last_in_group,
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

    pub(crate) fn request_missing_media(&mut self) {
        if !self.settings.media.auto_download_previews {
            return;
        }
        let window = if self.settings.app.low_memory { 12 } else { 24 };
        let start = self.cached_messages.len().saturating_sub(window);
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
            if !self.settings.app.low_memory
                && media.kind == MediaKind::Animation
                && !self.downloaded_files.contains_key(&media.file.id)
                && !self.requested_files.contains(&media.file.id)
                && (media.file.downloaded_path().is_some() || media.file.size <= 4 * 1024 * 1024)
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
                if self.minithumbnails.len() >= 48 {
                    self.minithumbnails.clear();
                }
                self.minithumbnails.insert(
                    msg.id(),
                    Arc::new(Image::from_bytes(ImageFormat::Jpeg, bytes)),
                );
            }
        }
    }

    pub(crate) fn activate_sticker_set(&mut self, set: StickerSetEntry) {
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

    pub(crate) fn handle_event(&mut self, event: GuiEvent, cx: &mut Context<Self>) {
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
                    if let Some((target_cid, target_mid)) = self.pending_jump
                        && target_cid == self.store.open_chat_id_i64()
                        && self.cached_message_index.contains_key(&target_mid)
                    {
                        self.pending_jump = None;
                        self.jump_to_message(target_mid, cx);
                    }
                }
            }
            GuiEvent::Status(msg, is_err) => {
                self.status = Some((msg, is_err));
            }
            GuiEvent::FilesPicked(paths) => {
                if !paths.is_empty() {
                    self.overlay_input.update(cx, |i, cx| i.clear(cx));
                    self.overlay = ActiveOverlay::SendAsPrompt { paths };
                }
            }
            GuiEvent::SearchResults(results) => {
                if let ActiveOverlay::SearchMessages { results: ref mut r } = self.overlay {
                    *r = results;
                }
            }
            GuiEvent::GlobalSearchResults(results) => {
                if let ActiveOverlay::GlobalSearch { results: ref mut r } = self.overlay {
                    *r = results;
                }
            }
            GuiEvent::JumpToMessage {
                chat_id,
                message_id,
            } => {
                if chat_id == self.store.open_chat_id_i64() {
                    self.jump_to_message(message_id, cx);
                } else {
                    self.pending_jump = Some((chat_id, message_id));
                    self.open_chat(chat_id, cx);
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
}
