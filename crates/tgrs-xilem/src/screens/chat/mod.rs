//! Active chat pane screen: header, pinned banner, virtualized timeline, inline bot popup, and composer.

use tgrs_core::model::{ChatKind, MediaKind, TdMessageSender, format_short_timestamp, format_size};
use tgrs_xilem_ui::{
    atoms::{
        badge::badge,
        button::{chip_button, svg_accent_button, svg_icon_button},
        date_pill::date_pill,
        divider::h_divider,
        label::{heading_label, muted_label},
    },
    icons::Icon,
    molecules::{
        action_row::action_row,
        message_card::{MessageCardProps, message_card},
    },
    tokens::Theme,
};
use xilem::{
    Color, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{
            Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{
        FlexExt, ScrollDirection, flex_col, flex_row, label, portal, sized_box, text_input,
        virtual_scroll,
    },
};

use crate::state::{ActiveOverlay, AppState, GuiCommand, TimelineRow};

/// Official Telegram Desktop `st::msgMaxWidth` (430px).
const MSG_MAX_WIDTH: f64 = 430.0;

pub fn chat_pane_view(state: &mut AppState, theme: Theme) -> Box<xilem::AnyWidgetView<AppState>> {
    let chat_id = state.store.open_chat_id_i64();
    if chat_id == 0 {
        return flex_col((
            date_pill("Select a chat to start messaging".to_owned(), theme),
            muted_label(
                "Shared config: ~/.config/tgrs/config.toml".to_owned(),
                theme,
            ),
        ))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(theme.spacing.sm))
        .boxed();
    }

    let chat_title = state
        .store
        .name_of_open_chat_id()
        .unwrap_or_else(|| format!("Chat {chat_id}"));
    let is_forum = state.store.open_chat_is_forum();
    let subtitle = state
        .store
        .open_chat_activity(std::time::Instant::now())
        .or_else(|| {
            state
                .store
                .open_topic()
                .map(|t| format!("Topic: {}", t.name))
        })
        .unwrap_or_else(|| {
            if is_forum {
                "forum".to_owned()
            } else {
                "last seen recently".to_owned()
            }
        });

    let header: Box<xilem::AnyWidgetView<AppState>> = if !state.selected_messages.is_empty() {
        let count = state.selected_messages.len();
        flex_row((
            heading_label(format!("{count} selected"), theme).flex(1.0),
            chip_button(
                format!("Forward ({count})"),
                true,
                theme,
                move |s: &mut AppState| {
                    let mut ids: Vec<i64> = s.selected_messages.iter().copied().collect();
                    ids.sort_unstable();
                    s.overlay = ActiveOverlay::ForwardPicker {
                        from_chat_id: chat_id,
                        message_ids: ids,
                        filter: String::new(),
                        send_copy: false,
                    };
                },
            ),
            chip_button(
                format!("Copy ({count})"),
                false,
                theme,
                |s: &mut AppState| {
                    s.copy_selected_messages();
                },
            ),
            chip_button(
                format!("Delete ({count})"),
                false,
                theme,
                move |s: &mut AppState| {
                    let ids: Vec<i64> = s.selected_messages.drain().collect();
                    s.send(GuiCommand::DeleteMessages {
                        chat_id,
                        message_ids: ids,
                        revoke: false,
                    });
                },
            ),
            chip_button("Cancel".to_owned(), false, theme, |s: &mut AppState| {
                s.selected_messages.clear();
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(6.0))
        .padding(Padding::from_vh(Length::px(9.0), Length::px(16.0)))
        .background_color(theme.palette.surface)
        .boxed()
    } else {
        flex_row((
            flex_col((
                heading_label(chat_title, theme),
                muted_label(subtitle, theme),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::px(1.0))
            .flex(1.0),
            is_forum.then(|| {
                svg_icon_button(
                    Icon::Topics,
                    state.overlay == ActiveOverlay::Topics,
                    move |s: &mut AppState| {
                        s.send(GuiCommand::LoadTopics(chat_id));
                        s.overlay = ActiveOverlay::Topics;
                    },
                )
            }),
            svg_icon_button(
                Icon::Search,
                matches!(state.overlay, ActiveOverlay::SearchMessages { .. }),
                |s: &mut AppState| {
                    s.overlay = ActiveOverlay::SearchMessages {
                        query: String::new(),
                        results: Vec::new(),
                    };
                },
            ),
            svg_icon_button(
                Icon::Pin,
                matches!(state.overlay, ActiveOverlay::PinnedMessages { .. }),
                move |s: &mut AppState| {
                    s.send(GuiCommand::LoadPinnedMessages(chat_id));
                },
            ),
            svg_icon_button(
                Icon::Info,
                matches!(state.overlay, ActiveOverlay::Profile { .. }),
                move |s: &mut AppState| {
                    s.send(GuiCommand::LoadProfile(chat_id));
                    s.overlay = ActiveOverlay::Profile { chat_id };
                },
            ),
            svg_icon_button(
                Icon::MoreVertical,
                matches!(state.overlay, ActiveOverlay::ChatActions { .. }),
                move |s: &mut AppState| {
                    s.overlay = ActiveOverlay::ChatActions { chat_id };
                },
            ),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0))
        .padding(Padding::from_vh(Length::px(9.0), Length::px(16.0)))
        .background_color(theme.palette.surface)
        .boxed()
    };

    let pinned_msgs = state.store.open_chat_pinned_snapshot();
    let pinned_strip: Option<Box<xilem::AnyWidgetView<AppState>>> =
        (!pinned_msgs.is_empty()).then(|| {
            let total = pinned_msgs.len();
            let idx = state.pinned_index % total;
            let pm = &pinned_msgs[idx];
            let target_id = pm.id();
            let pin_title = if total == 1 {
                "Pinned message".to_owned()
            } else {
                format!("Pinned message #{}", idx + 1)
            };
            let snippet = pm.pinned_strip_preview(72);
            flex_row((
                sized_box(label(""))
                    .width(Length::px(3.0))
                    .height(Length::px(28.0))
                    .background_color(theme.palette.accent_text)
                    .corner_radius(Length::px(2.0)),
                action_row(pin_title, Some(snippet), theme, move |s: &mut AppState| {
                    s.jump_to_message(target_id);
                    s.pinned_index = (s.pinned_index + 1) % total.max(1);
                })
                .flex(1.0),
                svg_icon_button(Icon::Pin, false, move |s: &mut AppState| {
                    s.send(GuiCommand::LoadPinnedMessages(chat_id));
                }),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(8.0))
            .padding(Padding::from_vh(Length::px(4.0), Length::px(14.0)))
            .background_color(theme.palette.surface)
            .boxed()
        });

    let is_group_chat = state
        .store
        .chat_state(chat_id)
        .is_some_and(|cs| cs.kind == ChatKind::Group);

    let selected_msg_id = match state.overlay {
        ActiveOverlay::MessageActions { message_id, .. } => Some(message_id),
        _ => None,
    };
    let row_count = state.timeline_rows.len();
    let jump_to = state.timeline_jump_to.take().filter(|&idx| idx < row_count);

    // Bottom-anchored virtualized timeline:
    // - Index 0 is the newest message at the bottom.
    // - Only visible items are instantiated and laid out.
    // - Scrolling near the top (older end) auto-triggers `LoadMoreHistory` without jumping.
    let timeline = virtual_scroll(row_count, move |s: &mut AppState, idx: usize| {
        let Some(row) = s.timeline_rows.get(idx) else {
            return sized_box(label("")).height(Length::px(24.0)).boxed();
        };
        match row {
            TimelineRow::DateDivider(day) => sized_box(date_pill(day.clone(), theme))
                .padding(Padding::from_vh(Length::px(8.0), Length::px(0.0)))
                .width(Dim::Stretch)
                .boxed(),
            TimelineRow::UnreadDivider(count) => sized_box(
                label(if *count == 1 {
                    "1 unread message".to_owned()
                } else {
                    format!("{count} unread messages")
                })
                .font(theme.font_family())
                .text_size(theme.typography.small)
                .color(theme.palette.accent_text),
            )
            .padding(Padding::from_vh(Length::px(5.0), Length::px(16.0)))
            .background_color(theme.palette.surface)
            .width(Dim::Stretch)
            .boxed(),
            TimelineRow::Message {
                msg_index,
                is_grouped,
                is_last_in_group,
            } => {
                let Some(msg) = s.cached_messages.get(*msg_index) else {
                    return sized_box(label("")).height(Length::px(24.0)).boxed();
                };
                let mid = msg.id();
                let me_id = s.store.me();
                let sender_ref = msg.sender();
                let sender_id = match sender_ref {
                    TdMessageSender::User(uid) => uid,
                    TdMessageSender::Chat(cid_s) => cid_s,
                };
                let is_outgoing = matches!(
                    sender_ref,
                    TdMessageSender::User(uid) if uid == me_id
                );
                let sender = s
                    .store
                    .sender_name(sender_ref)
                    .or_else(|| {
                        (!is_outgoing)
                            .then(|| s.store.name_of_open_chat_id())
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
                    meta.push_str(" ✓✓");
                }

                let media = msg.media();
                let is_sticker = media.is_some_and(|m| m.kind == MediaKind::Sticker);
                let preview_image = media
                    .and_then(|m| m.inline_preview())
                    .and_then(|p| s.preview_brush(p.id))
                    .or_else(|| s.minithumbnails.get(&mid).cloned());
                let preview_size = media
                    .map(|m| fit_media_box(m.width, m.height, is_sticker))
                    .unwrap_or((240.0, 180.0));

                // Hide noisy file metadata bar when a photo/sticker preview is already displayed.
                let media_label = media.and_then(|m| {
                    if preview_image.is_some()
                        && matches!(
                            m.kind,
                            MediaKind::Photo | MediaKind::Sticker | MediaKind::Animation
                        )
                    {
                        None
                    } else {
                        Some(format!(
                            "{} · {} ({})",
                            m.kind.label(),
                            m.suggested_file_name(),
                            format_size(m.file.size)
                        ))
                    }
                });

                let first_link = msg.links().into_iter().next();
                let link_for_cb = first_link.clone();

                let reactions: Vec<(String, i32, bool)> = msg
                    .reactions()
                    .iter()
                    .map(|r| (r.emoji.clone(), r.count, r.chosen))
                    .collect();

                let mut reply_target_id: Option<i64> = None;
                let reply_preview = msg.reply_to().map(|r| match r {
                    tgrs_core::model::TdMessageReplyTo::Message(rm) => {
                        reply_target_id = Some(rm.message_id);
                        if let Some(&ridx) = s.cached_message_index.get(&rm.message_id)
                            && let Some(target) = s.cached_messages.get(ridx)
                        {
                            let rsender = s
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

                let is_multi_select = !s.selected_messages.is_empty();
                let is_selected = s.selected_messages.contains(&mid)
                    || s.highlighted_message_id == Some(mid)
                    || selected_msg_id == Some(mid);

                let props = MessageCardProps {
                    sender_id,
                    sender,
                    is_grouped: *is_grouped,
                    is_last_in_group: *is_last_in_group,
                    is_group_chat,
                    reply_preview,
                    forward_origin: msg
                        .forward_origin()
                        .map(|orig| s.store.forward_origin_label(orig)),
                    text: msg.message_content_to_string(),
                    media_label,
                    preview_image,
                    preview_size,
                    is_sticker,
                    meta,
                    reactions,
                    is_outgoing,
                    is_selected,
                    is_multi_select,
                    can_open_media: media.is_some(),
                    first_link,
                    max_bubble_width: MSG_MAX_WIDTH,
                };

                message_card(
                    props,
                    theme,
                    move |st: &mut AppState| {
                        st.highlighted_message_id = None;
                        if !st.selected_messages.is_empty() {
                            if !st.selected_messages.remove(&mid) {
                                st.selected_messages.insert(mid);
                            }
                        } else {
                            st.overlay = ActiveOverlay::MessageActions {
                                chat_id,
                                message_id: mid,
                            };
                        }
                    },
                    move |st: &mut AppState| {
                        st.send(GuiCommand::OpenMedia(mid));
                    },
                    move |st: &mut AppState| {
                        if let Some(ref url) = link_for_cb {
                            st.send(GuiCommand::OpenUrl(url.clone()));
                        }
                    },
                    move |st: &mut AppState, emoji: String| {
                        st.send(GuiCommand::SetReaction {
                            chat_id,
                            message_id: mid,
                            emoji,
                        });
                    },
                    move |st: &mut AppState| {
                        if let Some(target_id) = reply_target_id {
                            st.jump_to_message_from(target_id, Some(mid));
                        }
                    },
                )
                .boxed()
            }
        }
    })
    .direction(ScrollDirection::BottomToTop)
    .jump_to(jump_to)
    .on_scroll(move |s: &mut AppState, range: std::ops::Range<usize>| {
        if row_count > 0 && range.end + 8 >= row_count {
            s.send(GuiCommand::LoadMoreHistory);
        }
        xilem::core::MessageResult::Nop
    });

    // Reply or Edit banner above composer.
    let mode_banner: Option<Box<xilem::AnyWidgetView<AppState>>> =
        if let Some(eid) = state.editing_message_id {
            Some(
                flex_row((
                    muted_label(format!("Editing message #{eid}"), theme).flex(1.0),
                    svg_icon_button(Icon::Close, false, |s: &mut AppState| {
                        s.editing_message_id = None;
                        s.composer_text.clear();
                    }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .padding(Padding::from_vh(Length::px(4.0), Length::px(12.0)))
                .boxed(),
            )
        } else {
            state.reply_to.as_ref().map(|(rid, prev)| {
                flex_row((
                    muted_label(format!("Replying to #{rid}: {prev}"), theme).flex(1.0),
                    svg_icon_button(Icon::Close, false, |s: &mut AppState| {
                        s.reply_to = None;
                    }),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .padding(Padding::from_vh(Length::px(4.0), Length::px(12.0)))
                .boxed()
            })
        };

    let send_action = |s: &mut AppState| {
        let text = std::mem::take(&mut s.composer_text);
        s.inline_query = None;
        let reply_to = s.reply_to.take().map(|(id, _)| id);
        let edit_id = s.editing_message_id.take();
        let silent = s.send_silent;
        s.send(GuiCommand::SendMessage {
            text,
            reply_to,
            edit_id,
            silent,
        });
    };

    // Telegram Desktop-style `@bot query` inline results panel above the composer.
    let inline_panel = state.inline_query.as_ref().map(|iq| {
        let header_title = if iq.query.is_empty() {
            format!("@{}", iq.bot_username)
        } else {
            format!("@{} {}", iq.bot_username, iq.query)
        };
        let header = flex_row((
            badge(
                "INLINE BOT".to_owned(),
                theme.palette.surface_elevated,
                theme.palette.accent_text,
                theme,
            ),
            label(header_title)
                .text_size(theme.typography.small)
                .color(theme.palette.text_primary)
                .flex(1.0),
            iq.loading
                .then(|| muted_label("Loading…".to_owned(), theme)),
            svg_icon_button(Icon::Close, false, |s: &mut AppState| {
                s.inline_query = None;
            }),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(8.0))
        .padding(Padding::from_vh(Length::px(6.0), Length::px(12.0)));

        let error_row = iq.error.as_ref().map(|err| {
            sized_box(
                label(err.clone())
                    .text_size(theme.typography.small)
                    .color(theme.palette.danger),
            )
            .padding(Padding::from_vh(Length::px(4.0), Length::px(12.0)))
        });

        let result_rows: Vec<_> = iq
            .response
            .as_ref()
            .map(|resp| {
                let query_id = resp.query_id;
                resp.results
                    .iter()
                    .take(12)
                    .map(|res| {
                        let result_id = res.id.clone();
                        let primary = format!("[{}] {}", res.kind.label(), res.title);
                        let secondary =
                            (!res.description.is_empty()).then(|| res.description.clone());
                        action_row(primary, secondary, theme, move |s: &mut AppState| {
                            let reply_to = s.reply_to.take().map(|(id, _)| id);
                            let silent = s.send_silent;
                            s.composer_text.clear();
                            s.inline_query = None;
                            s.send(GuiCommand::SendInlineResult {
                                chat_id,
                                query_id,
                                result_id: result_id.clone(),
                                reply_to,
                                silent,
                            });
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();

        let empty_hint = (!iq.loading && iq.error.is_none() && result_rows.is_empty()).then(|| {
            sized_box(muted_label(
                "No results from this bot yet.".to_owned(),
                theme,
            ))
            .padding(Padding::from_vh(Length::px(6.0), Length::px(12.0)))
        });

        let body = sized_box(
            portal(
                flex_col((
                    error_row,
                    empty_hint,
                    flex_col(result_rows)
                        .cross_axis_alignment(CrossAxisAlignment::Stretch)
                        .gap(Length::px(2.0)),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .padding(Padding::from_vh(Length::px(4.0), Length::px(8.0))),
            )
            .constrain_horizontal(true),
        )
        .height(Length::px(180.0));

        flex_col((h_divider(theme), header, h_divider(theme), body))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(0.0))
            .background_color(theme.palette.surface)
    });

    let composer = flex_col((
        inline_panel,
        mode_banner,
        flex_row((
            svg_icon_button(Icon::Attach, false, |s: &mut AppState| {
                s.send(GuiCommand::PickFiles);
            }),
            svg_icon_button(Icon::Paste, false, |s: &mut AppState| {
                s.send(GuiCommand::PasteAttachment);
            }),
            text_input(state.composer_text.clone(), |s: &mut AppState, val| {
                s.set_composer_text(val);
            })
            .font(theme.font_family())
            .placeholder("Write a message...")
            .on_enter(move |s: &mut AppState, _| send_action(s))
            .background_color(Color::TRANSPARENT)
            .corner_radius(Length::px(0.0))
            .padding(Padding::from_vh(Length::px(8.0), Length::px(6.0)))
            .flex(1.0),
            svg_icon_button(
                Icon::Emoji,
                matches!(state.overlay, ActiveOverlay::StickerPicker { .. }),
                |s: &mut AppState| {
                    s.send(GuiCommand::LoadStickerSets);
                },
            ),
            svg_icon_button(
                if state.send_silent {
                    Icon::BellOff
                } else {
                    Icon::Bell
                },
                state.send_silent,
                |s: &mut AppState| {
                    s.send_silent = !s.send_silent;
                },
            ),
            svg_accent_button(Icon::Send, send_action),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0))
        .padding(Padding::from_vh(Length::px(6.0), Length::px(10.0))),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(0.0))
    .background_color(theme.palette.surface);

    let (unread_count, unread_mentions) = state.store.open_chat_unread_counts();
    let quick_bar = (row_count > 0).then(|| {
        let mention_btn = (unread_mentions > 0).then(|| {
            chip_button(
                format!("@ {unread_mentions}"),
                true,
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::JumpNextUnreadMention(chat_id));
                },
            )
        });
        let has_return = !state.reply_returns.is_empty();
        let down_label = if has_return {
            "↩ Back".to_owned()
        } else if unread_count > 0 {
            format!("↓ {unread_count}")
        } else {
            "↓".to_owned()
        };
        flex_row((
            chip_button(
                "↑ Edit last".to_owned(),
                false,
                theme,
                |s: &mut AppState| {
                    let me_id = s.store.me();
                    if let Some(m) = s.cached_messages.iter().rev().find(|m| {
                        matches!(m.sender(), TdMessageSender::User(uid) if uid == me_id)
                            && !m.message_content_to_string().trim().is_empty()
                    }) {
                        s.editing_message_id = Some(m.id());
                        s.reply_to = None;
                        s.composer_text = m.message_content_to_string();
                    }
                },
            ),
            mention_btn,
            chip_button(
                down_label,
                has_return || unread_count > 0,
                theme,
                |s: &mut AppState| {
                    s.scroll_down_or_return();
                },
            ),
        ))
        .main_axis_alignment(MainAxisAlignment::End)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(6.0))
        .padding(Padding::from_vh(Length::px(4.0), Length::px(14.0)))
    });

    flex_col((
        header,
        h_divider(theme),
        pinned_strip,
        timeline.flex(1.0),
        quick_bar,
        h_divider(theme),
        composer,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(0.0))
    .boxed()
}

/// Scales natural `(w, h)` into Telegram Desktop's inline preview bounds while preserving aspect ratio.
fn fit_media_box(w: i32, h: i32, is_sticker: bool) -> (f64, f64) {
    let (max_w, max_h) = if is_sticker {
        (180.0, 180.0)
    } else {
        (340.0, 280.0)
    };
    if w <= 0 || h <= 0 {
        return if is_sticker {
            (160.0, 160.0)
        } else {
            (260.0, 190.0)
        };
    }
    let wf = f64::from(w);
    let hf = f64::from(h);
    let scale = (max_w / wf).min(max_h / hf).min(1.0);
    ((wf * scale).max(64.0), (hf * scale).max(64.0))
}

#[cfg(test)]
mod tests;
