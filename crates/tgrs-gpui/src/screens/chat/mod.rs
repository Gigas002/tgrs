//! Active chat header, pinned strip, virtualized timeline, and message rows.

use gpui::{
    Context, Div, Focusable, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit,
    div, img, list, prelude::*, px, rgb, svg,
};

use tgrs_core::model::{
    ChatKind, MediaKind, MessageEntry, TdMessageSender, format_short_timestamp, format_size,
};
use tgrs_gpui_ui::{
    atoms::{
        avatar::{avatar_circle, avatar_color, initials_of},
        selectable_text::{SelectableText, StyledRun, word_bounds_at},
    },
    tokens::NightPalette,
};

use crate::{
    app::{MSG_MAX_WIDTH, TelegramApp, helpers::*},
    state::{ActiveOverlay, ContextMenu, GuiCommand, TextSelectionState, TimelineRow},
};

impl TelegramApp {
    pub(crate) fn render_chat_pane(&mut self, cx: &mut Context<Self>) -> Div {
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
                                    this.overlay_input.update(cx, |i, cx| i.clear(cx));
                                    this.overlay = ActiveOverlay::ForwardPicker {
                                        from_chat_id: chat_id,
                                        message_ids: ids_fwd.clone(),
                                        send_copy: false,
                                    };
                                    this.selected_messages.clear();
                                    cx.notify();
                                }))
                                .child(format!("Forward ({count})")),
                        )
                        .child(
                            div()
                                .id("sel-copy")
                                .px(px(14.))
                                .py(px(6.))
                                .rounded(px(6.))
                                .bg(NightPalette::surface_elevated())
                                .hover(|s| s.bg(NightPalette::surface_hover()))
                                .text_sm()
                                .text_color(NightPalette::text_primary())
                                .cursor_pointer()
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.copy_selected_messages(cx);
                                    this.selected_messages.clear();
                                    cx.notify();
                                }))
                                .child(format!("Copy ({count})")),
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

        // 44px persistent Pinned Message Strip bar directly under the 54px Top Bar.
        let pinned_msgs = self.store.open_chat_pinned_snapshot();
        let pinned_bar = (!pinned_msgs.is_empty()).then(|| {
            let total = pinned_msgs.len();
            let idx = self.pinned_index % total;
            let pm = &pinned_msgs[idx];
            let target_id = pm.id();
            let label = if total == 1 {
                "Pinned message".to_owned()
            } else {
                format!("Pinned message #{}", idx + 1)
            };
            let snippet = pm.pinned_strip_preview(84);
            div()
                .id("pinned-strip")
                .h(px(44.))
                .px(px(14.))
                .bg(NightPalette::surface())
                .border_b_1()
                .border_color(NightPalette::border())
                .hover(|s| s.bg(NightPalette::surface_hover()))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.jump_to_message(target_id, cx);
                    this.pinned_index = (this.pinned_index + 1) % total.max(1);
                    cx.notify();
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .w(px(3.))
                                .h(px(28.))
                                .rounded(px(2.))
                                .bg(NightPalette::accent_text())
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(NightPalette::accent_text())
                                        .child(label),
                                )
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .text_color(NightPalette::text_secondary())
                                        .child(snippet),
                                ),
                        ),
                )
                .child(icon_btn(
                    "btn-pin-strip-all",
                    "icons/menu.svg",
                    false,
                    cx.listener(move |this, _, _, _| {
                        this.send(GuiCommand::LoadPinnedMessages(chat_id));
                    }),
                ))
        });

        let is_group_chat = self
            .store
            .chat_state(chat_id)
            .is_some_and(|cs| cs.kind == ChatKind::Group);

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
                    TimelineRow::UnreadDivider(count) => div()
                        .w_full()
                        .my(px(6.))
                        .py(px(5.))
                        .bg(NightPalette::surface())
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(NightPalette::accent_text())
                                .child(if *count == 1 {
                                    "1 unread message".to_owned()
                                } else {
                                    format!("{count} unread messages")
                                }),
                        )
                        .into_any_element(),
                    TimelineRow::Message {
                        msg_index,
                        is_grouped,
                        is_last_in_group,
                    } => {
                        let Some(msg) = this.cached_messages.get(*msg_index) else {
                            return div().into_any_element();
                        };
                        this.render_message_row(
                            chat_id,
                            msg,
                            *is_grouped,
                            *is_last_in_group,
                            is_group_chat,
                            cx,
                        )
                        .into_any_element()
                    }
                }
            }),
        )
        .flex_1()
        .w_full();

        let composer_area = self.render_composer(chat_id, cx);
        let has_rows = !self.timeline_rows.is_empty();
        let last_row = self.timeline_rows.len().saturating_sub(1);
        let (unread_count, unread_mentions) = self.store.open_chat_unread_counts();
        let timeline_wrap = div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(timeline)
            .when(has_rows && unread_mentions > 0, |w| {
                w.child(
                    div()
                        .id("btn-unread-mentions")
                        .absolute()
                        .bottom(px(60.))
                        .right(px(16.))
                        .size(px(38.))
                        .rounded_full()
                        .bg(NightPalette::surface_elevated())
                        .border_1()
                        .border_color(NightPalette::border())
                        .shadow_md()
                        .hover(|s| s.bg(NightPalette::surface_hover()))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(NightPalette::text_primary())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.timeline_list.scroll_to_reveal_item(last_row);
                            cx.notify();
                        }))
                        .child("@")
                        .child(
                            div()
                                .absolute()
                                .top(px(-5.))
                                .right(px(-3.))
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(9.))
                                .bg(NightPalette::badge_unread())
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .child(unread_mentions.to_string()),
                        ),
                )
            })
            .when(has_rows, |w| {
                let has_return = !self.reply_returns.is_empty();
                w.child(
                    div()
                        .id("btn-scroll-bottom")
                        .absolute()
                        .bottom(px(12.))
                        .right(px(16.))
                        .size(px(38.))
                        .rounded_full()
                        .bg(NightPalette::surface_elevated())
                        .border_1()
                        .border_color(NightPalette::border())
                        .shadow_md()
                        .hover(|s| s.bg(NightPalette::surface_hover()))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_sm()
                        .font_weight(gpui::FontWeight::BOLD)
                        .text_color(if has_return {
                            NightPalette::accent_text()
                        } else {
                            NightPalette::text_primary()
                        })
                        .on_click(cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                            this.scroll_down_or_return(ev.modifiers().control, cx);
                        }))
                        .child(if has_return { "↩" } else { "↓" })
                        .when(unread_count > 0 && !has_return, |btn| {
                            btn.child(
                                div()
                                    .absolute()
                                    .top(px(-5.))
                                    .right(px(-3.))
                                    .px(px(5.))
                                    .py(px(1.))
                                    .rounded(px(9.))
                                    .bg(NightPalette::badge_unread())
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(rgb(0xFFFFFF))
                                    .child(unread_count.to_string()),
                            )
                        }),
                )
            });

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
            .on_drop(cx.listener(|this, external: &gpui::ExternalPaths, _, cx| {
                let paths: Vec<String> = external
                    .paths()
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect();
                if !paths.is_empty() {
                    this.overlay_input.update(cx, |i, cx| i.clear(cx));
                    this.overlay = ActiveOverlay::SendAsPrompt { paths };
                    cx.notify();
                }
            }))
            .child(header)
            .children(pinned_bar)
            .child(timeline_wrap)
            .child(composer_area)
    }

    pub(crate) fn render_message_row(
        &self,
        chat_id: i64,
        msg: &MessageEntry,
        is_grouped: bool,
        is_last_in_group: bool,
        is_group_chat: bool,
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
                    (
                        Some(rm.message_id),
                        rsender,
                        target.pinned_strip_preview(48),
                    )
                } else {
                    (
                        Some(rm.message_id),
                        "Reply".to_owned(),
                        format!("Message #{}", rm.message_id),
                    )
                }
            }
            tgrs_core::model::TdMessageReplyTo::Story(_) => {
                (None, "Story".to_owned(), "Replied to story".to_owned())
            }
        });

        let forward_origin = msg
            .forward_origin()
            .map(|orig| self.store.forward_origin_label(orig));
        let (text, styled_runs) = extract_styled_runs(msg);
        let has_spoiler = msg.has_spoiler();
        let spoiler_revealed = !has_spoiler || self.revealed_spoilers.contains(&mid);
        let reply_preview_snippet = msg.pinned_strip_preview(64);
        let first_link = msg.links().into_iter().next();
        let is_highlighted = self.highlighted_message_id == Some(mid);
        let active_text_sel = self
            .text_selection
            .as_ref()
            .filter(|s| s.message_id == mid)
            .map(|s| (s.range(), s.dragging));

        let bubble_bg = if transparent_sticker {
            gpui::rgba(0x00000000)
        } else if is_outgoing {
            NightPalette::bubble_out()
        } else {
            NightPalette::bubble_in()
        };

        let bubble = div()
            .max_w(px(MSG_MAX_WIDTH))
            .px(if transparent_sticker { px(2.) } else { px(12.) })
            .py(if transparent_sticker { px(2.) } else { px(7.) })
            .rounded_tl(px(12.))
            .rounded_tr(px(12.))
            .rounded_bl(if is_outgoing { px(12.) } else { px(4.) })
            .rounded_br(if is_outgoing { px(4.) } else { px(12.) })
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
                        .child(sender.clone()),
                )
            })
            .when_some(
                (!transparent_sticker).then_some(forward_origin).flatten(),
                |b, orig| {
                    b.child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::MEDIUM)
                            .text_color(NightPalette::accent_text())
                            .child(format!("Forwarded from {orig}")),
                    )
                },
            )
            .when_some(reply_info, |b, (target_id, rsender, rtext)| {
                b.child(
                    div()
                        .id(("reply-jump", mid as usize))
                        .flex()
                        .gap(px(6.))
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(6.))
                        .bg(NightPalette::reply_bg())
                        .border_l_2()
                        .border_color(NightPalette::accent_text())
                        .when(target_id.is_some(), |el| {
                            el.cursor_pointer()
                                .hover(|s| s.bg(NightPalette::surface_elevated()))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(tid) = target_id {
                                this.jump_to_message_from(tid, Some(mid), cx);
                            }
                        }))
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
                let entity = cx.entity().clone();
                let entity_move = cx.entity().clone();
                let entity_up = cx.entity().clone();
                let text_for_sel = text.clone();
                let (sel_range, sel_dragging) = active_text_sel
                    .map(|(r, d)| (Some(r), d))
                    .unwrap_or((None, false));
                b.child(
                    SelectableText::new(
                        ("msg-text", mid as usize),
                        text.clone(),
                        NightPalette::text_primary().into(),
                        NightPalette::text_selection(),
                    )
                    .styled_runs(styled_runs)
                    .accent_color(NightPalette::accent_text().into())
                    .spoiler_revealed(spoiler_revealed)
                    .text_metrics(px(14.0), px(20.0))
                    .selection(sel_range)
                    .dragging(sel_dragging)
                    .on_mouse_down(move |idx, clicks, window, cx| {
                        let text_copy = text_for_sel.clone();
                        entity.update(cx, |this, cx| {
                            this.context_menu = None;
                            let fh = this.focus_handle(cx);
                            window.focus(&fh, cx);
                            let (anchor, cursor, dragging) = if clicks >= 3 {
                                (0, text_copy.len(), false)
                            } else if clicks == 2 {
                                let r = word_bounds_at(&text_copy, idx);
                                (r.start, r.end, false)
                            } else {
                                (idx, idx, true)
                            };
                            this.text_selection = Some(TextSelectionState {
                                message_id: mid,
                                text: text_copy,
                                anchor,
                                cursor,
                                dragging,
                            });
                            cx.notify();
                        });
                    })
                    .on_mouse_move(move |idx, _, cx| {
                        entity_move.update(cx, |this, cx| {
                            if let Some(sel) = this.text_selection.as_mut()
                                && sel.message_id == mid
                                && sel.dragging
                                && sel.cursor != idx
                            {
                                sel.cursor = idx;
                                cx.notify();
                            }
                        });
                    })
                    .on_mouse_up(move |_, cx| {
                        entity_up.update(cx, |this, cx| {
                            if let Some(sel) = this.text_selection.as_mut()
                                && sel.message_id == mid
                                && sel.dragging
                            {
                                sel.dragging = false;
                                if sel.anchor == sel.cursor {
                                    this.text_selection = None;
                                    if has_spoiler && !this.revealed_spoilers.contains(&mid) {
                                        this.revealed_spoilers.insert(mid);
                                    }
                                }
                                cx.notify();
                            }
                        });
                    }),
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
                    msg.reactions().iter().enumerate().map(|(ridx, r)| {
                        let emoji = r.emoji.clone();
                        div()
                            .id((
                                "msg-react",
                                (mid as usize).wrapping_mul(31).wrapping_add(ridx),
                            ))
                            .px(px(7.))
                            .py(px(1.))
                            .rounded(px(10.))
                            .bg(if r.chosen {
                                NightPalette::accent()
                            } else {
                                NightPalette::surface_elevated()
                            })
                            .hover(|s| s.bg(NightPalette::surface_selected_hover()))
                            .cursor_pointer()
                            .text_xs()
                            .text_color(NightPalette::text_primary())
                            .on_click(cx.listener(move |this, _, _, _| {
                                this.send(GuiCommand::SetReaction {
                                    chat_id,
                                    message_id: mid,
                                    emoji: emoji.clone(),
                                });
                            }))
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
            .when(is_selected || is_highlighted, |row| {
                row.bg(NightPalette::selection_overlay())
            })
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
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    this.context_menu = None;
                    this.text_selection = None;
                    this.highlighted_message_id = None;
                    if ev.click_count == 2
                        && !ev.modifiers.control
                        && this.selected_messages.is_empty()
                    {
                        this.reply_to = Some((mid, reply_preview_snippet.clone()));
                        let fh = this.composer_input.read(cx).focus_handle(cx);
                        window.focus(&fh, cx);
                        cx.notify();
                        return;
                    }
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
                    .items_end()
                    .gap(px(8.))
                    .when(is_outgoing, |d| d.justify_end())
                    .when(!is_outgoing, |d| d.justify_start())
                    .when(!is_outgoing && is_group_chat, |d| {
                        if is_last_in_group {
                            d.child(avatar_circle(
                                initials_of(&sender),
                                avatar_color(sender_id),
                                33.0,
                                false,
                            ))
                        } else {
                            d.child(div().w(px(33.)).flex_shrink_0())
                        }
                    })
                    .child(bubble),
            )
    }
}

/// Flattens a [`MessageEntry`]'s structured [`tgrs_core::model::TextLine`] spans into
/// `(full_text, styled_runs)` whose byte offsets match `MessageEntry::message_content_to_string`.
fn extract_styled_runs(msg: &MessageEntry) -> (String, Vec<StyledRun>) {
    let mut text = String::new();
    let mut runs = Vec::new();
    for (line_idx, line) in msg.content().iter().enumerate() {
        if line_idx > 0 {
            text.push('\n');
        }
        for span in line {
            let start = text.len();
            text.push_str(&span.text);
            let end = text.len();
            let s = span.style;
            if end > start
                && (s.bold
                    || s.italic
                    || s.underline
                    || s.strikethrough
                    || s.dim
                    || s.code
                    || s.link
                    || s.mention
                    || s.spoiler)
            {
                runs.push(StyledRun {
                    range: start..end,
                    bold: s.bold,
                    italic: s.italic,
                    underline: s.underline,
                    strikethrough: s.strikethrough,
                    dim: s.dim,
                    code: s.code,
                    link: s.link,
                    mention: s.mention,
                    spoiler: s.spoiler,
                });
            }
        }
    }
    (text, runs)
}
