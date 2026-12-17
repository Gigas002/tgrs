//! Top-level Xilem views for `tgrs-gui`: auth flow, virtualized sidebar,
//! bottom-anchored virtualized chat timeline, composer, and parity overlays.

mod overlays;

use std::sync::Arc;

use tgrs_core::model::{MediaKind, TdMessageSender, format_short_timestamp, format_size};
use tgrs_xilem_ui::{
    atoms::{
        badge, chip_button, date_pill, folder_tab, h_divider, heading_label, muted_label,
        status_banner, svg_accent_button, svg_icon_button, v_divider,
    },
    icons::{Icon, qr_code_card},
    molecules::{ChatRowProps, MessageCardProps, action_row, chat_row, message_card},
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
        FlexExt, ScrollDirection, flex_col, flex_row, label, portal, sized_box, task, text_input,
        virtual_scroll,
    },
};

use crate::{
    bridge::run_backend,
    state::{ActiveOverlay, AppState, AuthAnswer, AuthPrompt, GuiCommand, GuiEvent, TimelineRow},
};

/// Official Telegram Desktop `st::msgMaxWidth` (430px).
const MSG_MAX_WIDTH: f64 = 430.0;

/// Root Xilem view function passed to `Xilem::new_simple`.
pub fn app_logic(state: &mut AppState) -> impl WidgetView<AppState> + use<> {
    let theme = state.theme;

    // Spawn the Tokio backend once via Xilem's `task` view (live TDLib or `--demo`).
    let backend_task = task(
        |proxy, state: &mut AppState| {
            let settings = state.settings.clone();
            let store = Arc::clone(&state.store);
            let rx = state.backend_rx.take();
            let demo = state.demo;
            async move {
                if let Some(rx) = rx {
                    if demo {
                        crate::bridge::demo::run_demo_backend(store, rx, proxy).await;
                    } else {
                        run_backend(settings, store, rx, proxy).await;
                    }
                }
            }
        },
        |state: &mut AppState, event: GuiEvent| {
            state.handle_event(event);
        },
    );

    let body: Box<xilem::AnyWidgetView<AppState>> = if state.auth == AuthPrompt::Ready {
        main_workspace(state, theme).boxed()
    } else {
        auth_screen(state, theme).boxed()
    };

    let status = state
        .status
        .as_ref()
        .map(|(msg, is_err)| status_banner(msg.clone(), *is_err, theme));

    let ui = flex_col((body.flex(1.0), status))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(0.0))
        .background_color(theme.palette.bg);
    xilem::core::fork(ui, backend_task)
}

fn auth_screen(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let (title, hint, show_qr_button, show_secondary, qr_block) = match &state.auth {
        AuthPrompt::Connecting => (
            "Connecting to Telegram…",
            "Initializing TDLib session",
            false,
            false,
            None,
        ),
        AuthPrompt::Login => (
            "Sign in to Telegram",
            "Enter your phone number with country code (e.g. +15551234567), or use QR login.",
            true,
            false,
            None,
        ),
        AuthPrompt::QrCode { link, .. } => (
            "Scan QR Code",
            "Open Telegram on your phone → Settings → Devices → Link Desktop Device.",
            false,
            false,
            Some((state.qr_tree.clone(), link.clone())),
        ),
        AuthPrompt::Code => (
            "Verification Code",
            "Enter the login code sent by Telegram.",
            false,
            false,
            None,
        ),
        AuthPrompt::EmailAddress => (
            "Email Address",
            "Telegram requires an email address to continue.",
            false,
            false,
            None,
        ),
        AuthPrompt::EmailCode => (
            "Email Code",
            "Enter the verification code sent to your email.",
            false,
            false,
            None,
        ),
        AuthPrompt::Password => (
            "Two-Step Verification",
            "Enter your Telegram cloud password.",
            false,
            false,
            None,
        ),
        AuthPrompt::Registration => (
            "Create Account",
            "Enter your first name (and optional last name).",
            false,
            true,
            None,
        ),
        AuthPrompt::Ready => ("Ready", "", false, false, None),
    };

    let is_connecting = state.auth == AuthPrompt::Connecting;
    let is_qr = matches!(state.auth, AuthPrompt::QrCode { .. });
    let auth_kind = state.auth.clone();

    let submit_input = move |s: &mut AppState| {
        let answer = match auth_kind {
            AuthPrompt::Login => AuthAnswer::Phone(s.auth_input.trim().to_owned()),
            AuthPrompt::Registration => AuthAnswer::Registration(
                s.auth_input.trim().to_owned(),
                s.auth_input_secondary.trim().to_owned(),
            ),
            _ => AuthAnswer::Text(s.auth_input.trim().to_owned()),
        };
        s.send(GuiCommand::Auth(answer));
    };

    let submit_clone = submit_input.clone();

    let card = flex_col((
        heading_label(title.to_owned(), theme),
        muted_label(hint.to_owned(), theme),
        state.auth_error.as_ref().map(|err| {
            label(err.clone())
                .text_size(theme.typography.small)
                .color(theme.palette.danger)
        }),
        qr_block.map(|(qr_tree, link)| {
            flex_col((
                qr_tree.map(|tree| {
                    flex_row((qr_code_card(tree, 240.0),))
                        .main_axis_alignment(MainAxisAlignment::Center)
                        .width(Dim::Stretch)
                }),
                muted_label(link, theme),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(theme.spacing.sm))
            .width(Dim::Stretch)
        }),
        (!is_connecting && !is_qr).then(|| {
            text_input(state.auth_input.clone(), |s: &mut AppState, val| {
                s.auth_input = val;
            })
            .placeholder("Type here…")
            .on_enter(move |s: &mut AppState, _| submit_clone(s))
        }),
        show_secondary.then(|| {
            text_input(
                state.auth_input_secondary.clone(),
                |s: &mut AppState, val| {
                    s.auth_input_secondary = val;
                },
            )
            .placeholder("Last name (optional)")
        }),
        (!is_connecting && !is_qr).then(|| {
            flex_row((
                chip_button("Continue".to_owned(), true, theme, submit_input),
                show_qr_button.then(|| {
                    chip_button(
                        "Login with QR Code".to_owned(),
                        false,
                        theme,
                        |s: &mut AppState| {
                            s.send(GuiCommand::Auth(AuthAnswer::QrCode));
                        },
                    )
                }),
            ))
            .gap(Length::px(theme.spacing.sm))
        }),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(theme.spacing.md))
    .padding(Length::px(24.0))
    .background_color(theme.palette.surface)
    .corner_radius(Length::px(theme.spacing.radius));

    flex_col((sized_box(card).width(Length::px(440.0)),))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
}

fn main_workspace(state: &mut AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let sidebar = sidebar_view(state, theme);
    let chat = chat_pane_view(state, theme);
    let overlay = overlays::overlay_view(state).map(|o| {
        flex_row((v_divider(theme), sized_box(o).width(Length::px(380.0))))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(0.0))
    });

    flex_row((
        sized_box(sidebar).width(Length::px(state.settings.gui.sidebar_width)),
        v_divider(theme),
        chat.flex(1.0),
        overlay,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(0.0))
}

fn sidebar_view(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let open_chat_id = state.store.open_chat_id_i64();
    let sidebar_width = state.settings.gui.sidebar_width;
    let chat_count = state.cached_chats.len();

    // Virtualized sidebar: only the ~15 visible rows are instantiated & laid out,
    // keeping scrolling instant even on real accounts with hundreds of chats.
    let chat_list = virtual_scroll(chat_count, move |s: &mut AppState, idx: usize| {
        let Some(c) = s.cached_chats.get(idx) else {
            return sized_box(label("")).height(Length::px(60.0)).boxed();
        };
        let cid = c.chat_id;
        let draft = s.store.draft(cid, None);
        let (last_text, last_time) = c
            .last_message
            .as_ref()
            .map(|m| {
                (
                    m.pinned_strip_preview(24),
                    format_short_timestamp(m.timestamp()),
                )
            })
            .unwrap_or_default();
        let props = ChatRowProps {
            id: cid,
            title: c.chat_name.clone(),
            snippet: if !draft.is_empty() {
                draft.clone()
            } else {
                last_text
            },
            time: last_time,
            unread_count: c.unread_count,
            is_muted: c.is_muted,
            is_pinned: c.is_pinned,
            is_selected: cid == open_chat_id,
            has_draft: !draft.is_empty(),
            row_width: sidebar_width,
        };
        chat_row(
            props,
            theme,
            move |st: &mut AppState| {
                let prev = st.store.open_chat_id_i64();
                if prev != 0 && prev != cid {
                    let prev_draft = st.composer_text.clone();
                    st.send(GuiCommand::SaveDraft {
                        chat_id: prev,
                        text: prev_draft,
                    });
                }
                st.composer_text = st.store.draft(cid, None);
                st.inline_query = None;
                st.reply_to = None;
                st.editing_message_id = None;
                st.timeline_jump_bottom = true;
                st.send(GuiCommand::OpenChat(cid));
            },
            move |st: &mut AppState| {
                st.overlay = ActiveOverlay::ChatActions { chat_id: cid };
            },
        )
        .boxed()
    })
    .direction(ScrollDirection::TopToBottom);

    // Telegram Desktop single-row sidebar header: ☰ SVG menu + rounded Search pill.
    let top_bar = flex_row((
        svg_icon_button(
            Icon::Menu,
            state.overlay == ActiveOverlay::MainMenu,
            |s: &mut AppState| {
                s.overlay = if s.overlay == ActiveOverlay::MainMenu {
                    ActiveOverlay::None
                } else {
                    ActiveOverlay::MainMenu
                };
            },
        ),
        text_input(state.chat_filter.clone(), |s: &mut AppState, val| {
            s.chat_filter = val;
            s.refresh_sidebar_cache();
        })
        .placeholder("Search")
        .background_color(theme.palette.surface_elevated)
        .corner_radius(Length::px(18.0))
        .padding(Padding::from_vh(Length::px(7.0), Length::px(14.0)))
        .flex(1.0),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(8.0))
    .padding(Padding::from_vh(Length::px(10.0), Length::px(12.0)));

    // Telegram Desktop folder strip with 2px active underline.
    let folder_tabs = flex_row((
        folder_tab(
            "All Chats".to_owned(),
            !state.show_archived,
            theme,
            |s: &mut AppState| {
                if s.show_archived {
                    s.show_archived = false;
                    s.refresh_sidebar_cache();
                }
            },
        ),
        folder_tab(
            "Archived".to_owned(),
            state.show_archived,
            theme,
            |s: &mut AppState| {
                if !s.show_archived {
                    s.show_archived = true;
                    s.refresh_sidebar_cache();
                }
            },
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(4.0))
    .padding(Padding::from_vh(Length::px(0.0), Length::px(10.0)));

    flex_col((top_bar, folder_tabs, h_divider(theme), chat_list.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(0.0))
        .background_color(theme.palette.surface)
}

fn chat_pane_view(state: &mut AppState, theme: Theme) -> Box<xilem::AnyWidgetView<AppState>> {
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

    let header = flex_row((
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
    .background_color(theme.palette.surface);

    let selected_msg_id = match state.overlay {
        ActiveOverlay::MessageActions { message_id, .. } => Some(message_id),
        _ => None,
    };
    let row_count = state.timeline_rows.len();
    let jump_to = if state.timeline_jump_bottom && row_count > 0 {
        state.timeline_jump_bottom = false;
        Some(0)
    } else {
        None
    };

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
            TimelineRow::Message {
                msg_index,
                is_grouped,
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

                let reactions: Vec<String> = msg
                    .reactions()
                    .iter()
                    .map(|r| {
                        if r.chosen {
                            format!("★ {} {}", r.emoji, r.count)
                        } else {
                            format!("{} {}", r.emoji, r.count)
                        }
                    })
                    .collect();

                let reply_preview = msg.reply_to().map(|r| match r {
                    tgrs_core::model::TdMessageReplyTo::Message(rm) => {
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

                let props = MessageCardProps {
                    sender_id,
                    sender,
                    is_grouped: *is_grouped,
                    reply_preview,
                    forward_origin: None,
                    text: msg.message_content_to_string(),
                    media_label,
                    preview_image,
                    preview_size,
                    is_sticker,
                    meta,
                    reactions,
                    is_outgoing,
                    is_selected: selected_msg_id == Some(mid),
                    can_open_media: media.is_some(),
                    first_link,
                    max_bubble_width: MSG_MAX_WIDTH,
                };

                message_card(
                    props,
                    theme,
                    move |st: &mut AppState| {
                        st.overlay = ActiveOverlay::MessageActions {
                            chat_id,
                            message_id: mid,
                        };
                    },
                    move |st: &mut AppState| {
                        st.send(GuiCommand::OpenMedia(mid));
                    },
                    move |st: &mut AppState| {
                        if let Some(ref url) = link_for_cb {
                            st.send(GuiCommand::OpenUrl(url.clone()));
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

    flex_col((
        header,
        h_divider(theme),
        timeline.flex(1.0),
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
