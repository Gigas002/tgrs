//! All TUI-parity modal/drawer overlays rendered inside `tgrs_xilem_ui::molecules::modal_shell`.

use tgrs_core::model::{
    NotificationOption, NotificationTarget, ProfileChange, format_short_timestamp, format_size,
};
use tgrs_tdlib::client::SendAs;
use tgrs_xilem_ui::{
    atoms::{chip_button, muted_label},
    classes::ClassExt,
    molecules::{action_row, modal_shell},
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{
        FlexExt, ObjectFit, button, flex_col, flex_row, image, label, sized_box, text_button,
        text_input,
    },
};

use crate::state::{ActiveOverlay, AppState, GuiCommand, NOTIFICATION_SCOPES};

/// Renders the currently open overlay modal, or `None` when no overlay is active.
pub fn overlay_view(state: &mut AppState) -> Option<impl WidgetView<AppState> + use<>> {
    let theme = state.theme;
    let overlay = state.overlay.clone();
    if matches!(overlay, ActiveOverlay::None) {
        return None;
    }

    let (title, subtitle, body): (String, Option<String>, Box<xilem::AnyWidgetView<AppState>>) =
        match overlay {
            ActiveOverlay::None => return None,
            ActiveOverlay::MainMenu => (
                "Telegram".to_owned(),
                state
                    .store
                    .my_name()
                    .or_else(|| Some("Account & Settings".to_owned())),
                main_menu_body(state, theme).boxed(),
            ),
            ActiveOverlay::MessageActions {
                chat_id,
                message_id,
            } => (
                "Message actions".to_owned(),
                Some(format!("Message #{message_id}")),
                message_actions_body(state, chat_id, message_id, theme).boxed(),
            ),
            ActiveOverlay::ChatActions { chat_id } => {
                let name = state
                    .store
                    .chat_state(chat_id)
                    .map(|c| c.title)
                    .unwrap_or_else(|| format!("Chat {chat_id}"));
                (
                    "Chat actions".to_owned(),
                    Some(name),
                    chat_actions_body(state, chat_id, theme).boxed(),
                )
            }
            ActiveOverlay::ForwardPicker {
                from_chat_id,
                message_id,
            } => (
                "Forward message".to_owned(),
                Some("Select a destination chat".to_owned()),
                forward_picker_body(state, from_chat_id, message_id, theme).boxed(),
            ),
            ActiveOverlay::ReactionPicker {
                chat_id,
                message_id,
                emojis,
            } => (
                "Add reaction".to_owned(),
                None,
                reaction_picker_body(chat_id, message_id, emojis, theme).boxed(),
            ),
            ActiveOverlay::StickerPicker { sets, active_set } => (
                "Stickers".to_owned(),
                active_set.as_ref().map(|s| s.title.clone()),
                sticker_picker_body(
                    state,
                    state.store.open_chat_id_i64(),
                    sets,
                    active_set,
                    theme,
                )
                .boxed(),
            ),
            ActiveOverlay::SendAsPrompt { paths } => (
                "Send media".to_owned(),
                Some(format!("{} file(s) selected", paths.len())),
                send_as_body(paths, theme).boxed(),
            ),
            ActiveOverlay::SearchMessages { query, results } => (
                "Search messages".to_owned(),
                state.store.name_of_open_chat_id(),
                search_messages_body(query, results, theme).boxed(),
            ),
            ActiveOverlay::PinnedMessages { messages } => (
                "Pinned messages".to_owned(),
                Some(format!("{} pinned", messages.len())),
                pinned_messages_body(messages, theme).boxed(),
            ),
            ActiveOverlay::Topics => (
                "Forum topics".to_owned(),
                state.store.name_of_open_chat_id(),
                topics_body(state, theme).boxed(),
            ),
            ActiveOverlay::Profile { chat_id } => (
                "Profile".to_owned(),
                None,
                profile_body(state, chat_id, theme).boxed(),
            ),
            ActiveOverlay::EditProfile {
                first_name,
                last_name,
                bio,
                username,
            } => (
                "Edit profile".to_owned(),
                None,
                edit_profile_body(first_name, last_name, bio, username, theme).boxed(),
            ),
            ActiveOverlay::Sessions { sessions } => (
                "Active sessions".to_owned(),
                Some(format!("{} devices", sessions.len())),
                sessions_body(sessions, theme).boxed(),
            ),
            ActiveOverlay::Storage { usage } => (
                "Storage & cache".to_owned(),
                None,
                storage_body(usage, theme).boxed(),
            ),
            ActiveOverlay::Downloads => (
                "Downloads".to_owned(),
                None,
                downloads_body(state, theme).boxed(),
            ),
            ActiveOverlay::BlockedList { blocked } => (
                "Blocked users & chats".to_owned(),
                Some(format!("{} blocked", blocked.len())),
                blocked_body(blocked, theme).boxed(),
            ),
            ActiveOverlay::PrivacySettings { settings } => (
                "Privacy settings".to_owned(),
                None,
                privacy_body(settings, theme).boxed(),
            ),
            ActiveOverlay::NotificationSettings { settings } => (
                "Notification settings".to_owned(),
                None,
                notification_settings_body(settings, theme).boxed(),
            ),
            ActiveOverlay::Report {
                chat_id,
                message_id,
                comment,
            } => (
                "Report".to_owned(),
                Some("Report spam or abuse to Telegram".to_owned()),
                report_body(chat_id, message_id, comment, theme).boxed(),
            ),
            ActiveOverlay::FindChat { query } => (
                "Find public chat".to_owned(),
                Some("Enter a @username".to_owned()),
                find_chat_body(query, theme).boxed(),
            ),
            ActiveOverlay::CommandGuide => (
                "tgrs-gui Guide".to_owned(),
                Some("Full TUI parity in Xilem GUI".to_owned()),
                command_guide_body(theme).boxed(),
            ),
        };

    Some(modal_shell(
        title,
        subtitle,
        body,
        theme,
        |s: &mut AppState| {
            s.overlay = ActiveOverlay::None;
        },
    ))
}

fn main_menu_body(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let me_chat_id = state.store.me();
    let open_chat_id = state.store.open_chat_id_i64();
    flex_col((
        action_row(
            "🔍  Find public chat (@username)".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.overlay = ActiveOverlay::FindChat {
                    query: String::new(),
                };
            },
        ),
        action_row(
            "👤  My Profile".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                if me_chat_id != 0 {
                    s.send(GuiCommand::LoadProfile(me_chat_id));
                    s.overlay = ActiveOverlay::Profile {
                        chat_id: me_chat_id,
                    };
                }
            },
        ),
        action_row(
            "🖥  Active Sessions".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::LoadSessions);
            },
        ),
        action_row(
            "💾  Storage & Cache".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::LoadStorage);
            },
        ),
        action_row(
            "⬇  Downloads".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.overlay = ActiveOverlay::Downloads;
            },
        ),
        action_row(
            "🚫  Blocked Users".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::LoadBlocked);
            },
        ),
        action_row(
            "🔒  Privacy & Security".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::LoadPrivacy);
            },
        ),
        action_row(
            "🔔  Notifications & Sounds".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::LoadNotificationSettings(
                    (open_chat_id != 0).then_some(open_chat_id),
                ));
            },
        ),
        action_row(
            "❓  Help & Shortcuts".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.overlay = ActiveOverlay::CommandGuide;
            },
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(6.0))
}

fn message_actions_body(
    state: &AppState,
    chat_id: i64,
    message_id: i64,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let entry = state.store.get_message(message_id);
    let preview = entry
        .as_ref()
        .map(|m| m.message_content_to_string())
        .unwrap_or_default();
    let has_media = entry.as_ref().is_some_and(|m| m.media().is_some());
    let is_pinned = entry.as_ref().is_some_and(|m| m.is_pinned());
    let edit_text = preview.clone();

    flex_col((
        action_row("Reply".to_owned(), None, theme, move |s: &mut AppState| {
            s.reply_to = Some((message_id, preview.clone()));
            s.editing_message_id = None;
            s.overlay = ActiveOverlay::None;
        }),
        action_row(
            "Edit message".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.editing_message_id = Some(message_id);
                s.reply_to = None;
                s.composer_text = edit_text.clone();
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            "Add reaction".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::LoadReactions {
                    chat_id,
                    message_id,
                });
            },
        ),
        action_row(
            "Forward".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.overlay = ActiveOverlay::ForwardPicker {
                    from_chat_id: chat_id,
                    message_id,
                };
            },
        ),
        action_row(
            if is_pinned {
                "Unpin message"
            } else {
                "Pin message"
            }
            .to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::PinMessage {
                    chat_id,
                    message_id,
                    pin: !is_pinned,
                });
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            "Copy message link".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::CopyMessageLink {
                    chat_id,
                    message_id,
                });
                s.overlay = ActiveOverlay::None;
            },
        ),
        has_media.then(|| {
            action_row(
                "Open media (XDG portal)".to_owned(),
                None,
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::OpenMedia(message_id));
                    s.overlay = ActiveOverlay::None;
                },
            )
        }),
        has_media.then(|| {
            action_row(
                "Save media to Downloads".to_owned(),
                None,
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::SaveMedia(message_id));
                    s.overlay = ActiveOverlay::None;
                },
            )
        }),
        action_row(
            "Delete for me".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::DeleteMessage {
                    chat_id,
                    message_id,
                    revoke: false,
                });
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            "Delete for everyone".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::DeleteMessage {
                    chat_id,
                    message_id,
                    revoke: true,
                });
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            "Report message".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.overlay = ActiveOverlay::Report {
                    chat_id,
                    message_id: Some(message_id),
                    comment: String::new(),
                };
            },
        ),
    ))
    .gap(Length::px(theme.spacing.xs))
}

fn chat_actions_body(
    state: &AppState,
    chat_id: i64,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let cs = state.store.chat_state(chat_id);
    let is_muted = cs.as_ref().is_some_and(|c| c.is_muted);
    let is_pinned = cs.as_ref().is_some_and(|c| c.is_pinned);
    let is_archived = cs.as_ref().is_some_and(|c| c.is_archived);
    let is_blocked = cs.as_ref().is_some_and(|c| c.is_blocked);

    flex_col((
        action_row(
            if is_muted {
                "Unmute notifications"
            } else {
                "Mute notifications"
            }
            .to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::SetChatMuted(chat_id, !is_muted));
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            if is_pinned { "Unpin chat" } else { "Pin chat" }.to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::SetChatPinned(chat_id, !is_pinned));
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            if is_archived {
                "Unarchive chat"
            } else {
                "Archive chat"
            }
            .to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::SetChatArchived(chat_id, !is_archived));
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            "Mark as read".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::SetChatRead(chat_id, true));
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            "Mark as unread".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::SetChatRead(chat_id, false));
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            "Clear chat history".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::ClearChatHistory(chat_id));
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            if is_blocked {
                "Unblock chat"
            } else {
                "Block chat"
            }
            .to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::SetChatBlocked(chat_id, !is_blocked));
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            "Leave chat".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::LeaveChat(chat_id));
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            "Delete chat".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::DeleteChat(chat_id));
                s.overlay = ActiveOverlay::None;
            },
        ),
        action_row(
            "Report chat".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.overlay = ActiveOverlay::Report {
                    chat_id,
                    message_id: None,
                    comment: String::new(),
                };
            },
        ),
    ))
    .gap(Length::px(theme.spacing.xs))
}

fn forward_picker_body(
    state: &AppState,
    from_chat_id: i64,
    message_id: i64,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let rows: Vec<_> = state
        .store
        .chat_list()
        .into_iter()
        .take(40)
        .map(|c| {
            let to_id = c.chat_id;
            action_row(c.chat_name, None, theme, move |s: &mut AppState| {
                s.send(GuiCommand::ForwardMessage {
                    from_chat_id,
                    message_id,
                    to_chat_id: to_id,
                });
                s.overlay = ActiveOverlay::None;
            })
        })
        .collect();
    flex_col(rows).gap(Length::px(theme.spacing.xs))
}

fn reaction_picker_body(
    chat_id: i64,
    message_id: i64,
    emojis: Vec<String>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let buttons: Vec<_> = emojis
        .into_iter()
        .map(|emoji| {
            let e2 = emoji.clone();
            chip_button(emoji, false, theme, move |s: &mut AppState| {
                s.send(GuiCommand::SetReaction {
                    chat_id,
                    message_id,
                    emoji: e2.clone(),
                });
                s.overlay = ActiveOverlay::None;
            })
        })
        .collect();
    flex_col(buttons).gap(Length::px(theme.spacing.xs))
}

fn sticker_picker_body(
    state: &AppState,
    chat_id: i64,
    sets: Vec<tgrs_core::model::StickerSetEntry>,
    active_set: Option<tgrs_core::model::StickerSetEntry>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let set_rows: Vec<_> = sets
        .into_iter()
        .map(|set| {
            let id = set.id;
            let count = format!("{} stickers", set.size);
            action_row(set.title, Some(count), theme, move |s: &mut AppState| {
                s.send(GuiCommand::LoadStickerSet(id));
            })
        })
        .collect();

    let sticker_rows: Vec<_> = active_set
        .map(|set| {
            set.stickers
                .into_iter()
                .map(|st| {
                    let preview_brush = st.preview.as_ref().and_then(|p| state.preview_brush(p.id));
                    let title = if st.emoji.is_empty() {
                        format!("Sticker #{}", st.file_id)
                    } else {
                        st.emoji.clone()
                    };
                    let thumb = preview_brush.map(|brush| {
                        sized_box(image(brush).fit(ObjectFit::Contain))
                            .width(Length::px(56.0))
                            .height(Length::px(56.0))
                    });
                    let row_content = flex_row((
                        thumb,
                        flex_col((
                            label(title)
                                .text_size(theme.typography.body)
                                .color(theme.palette.text_primary),
                            muted_label("Click to send".to_owned(), theme),
                        ))
                        .cross_axis_alignment(CrossAxisAlignment::Start)
                        .gap(Length::px(2.0))
                        .flex(1.0),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(Length::px(10.0))
                    .width(Dim::Stretch);

                    button(row_content, move |s: &mut AppState| {
                        if chat_id != 0 {
                            s.send(GuiCommand::SendSticker {
                                chat_id,
                                sticker: st.clone(),
                            });
                        }
                        s.overlay = ActiveOverlay::None;
                    })
                    .with_class("action-row")
                    .corner_radius(Length::px(8.0))
                    .padding(Padding::from_vh(Length::px(6.0), Length::px(10.0)))
                    .width(Dim::Stretch)
                })
                .collect()
        })
        .unwrap_or_default();

    flex_col((
        (!sticker_rows.is_empty())
            .then(|| flex_col(sticker_rows).gap(Length::px(theme.spacing.xs))),
        flex_col(set_rows).gap(Length::px(theme.spacing.xs)),
    ))
    .gap(Length::px(theme.spacing.md))
}

fn send_as_body(paths: Vec<String>, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let p1 = paths.clone();
    let p2 = paths.clone();
    let list = paths.join("\n");
    flex_col((
        muted_label(list, theme),
        flex_row((
            chip_button(
                "Send as Photos".to_owned(),
                true,
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::SendFiles {
                        paths: p1.clone(),
                        send_as: SendAs::Photos,
                    });
                    s.overlay = ActiveOverlay::None;
                },
            ),
            chip_button(
                "Send as Files".to_owned(),
                false,
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::SendFiles {
                        paths: p2.clone(),
                        send_as: SendAs::Files,
                    });
                    s.overlay = ActiveOverlay::None;
                },
            ),
        ))
        .gap(Length::px(theme.spacing.sm)),
    ))
    .gap(Length::px(theme.spacing.md))
}

fn search_messages_body(
    query: String,
    results: Vec<tgrs_core::model::MessageEntry>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let q_submit = query.clone();
    let rows: Vec<_> = results
        .into_iter()
        .map(|m| {
            let preview = m.pinned_strip_preview(80);
            let meta = format!(
                "Message #{} · {}",
                m.id(),
                format_short_timestamp(m.timestamp())
            );
            action_row(preview, Some(meta), theme, |s: &mut AppState| {
                s.overlay = ActiveOverlay::None;
            })
        })
        .collect();

    flex_col((
        flex_row((
            text_input(query, |s: &mut AppState, val| {
                if let ActiveOverlay::SearchMessages { ref mut query, .. } = s.overlay {
                    *query = val;
                }
            })
            .placeholder("Search in chat…")
            .on_enter(|s: &mut AppState, val| {
                s.send(GuiCommand::SearchMessages(val));
            })
            .flex(1.0),
            text_button("Search", move |s: &mut AppState| {
                s.send(GuiCommand::SearchMessages(q_submit.clone()));
            }),
        ))
        .gap(Length::px(theme.spacing.xs)),
        flex_col(rows).gap(Length::px(theme.spacing.xs)),
    ))
    .gap(Length::px(theme.spacing.sm))
}

fn pinned_messages_body(
    messages: Vec<tgrs_core::model::MessageEntry>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let rows: Vec<_> = messages
        .into_iter()
        .map(|m| {
            let meta = format!("#{} · {}", m.id(), format_short_timestamp(m.timestamp()));
            action_row(
                m.pinned_strip_preview(80),
                Some(meta),
                theme,
                |s: &mut AppState| {
                    s.overlay = ActiveOverlay::None;
                },
            )
        })
        .collect();
    flex_col(rows).gap(Length::px(theme.spacing.xs))
}

fn topics_body(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let mut items: Vec<(Option<i32>, String, Option<String>)> = vec![(
        None,
        "All messages".to_owned(),
        Some("Show every topic".to_owned()),
    )];
    for topic in state.store.open_chat_topics_snapshot() {
        let sub = (topic.unread_count > 0).then(|| format!("{} unread", topic.unread_count));
        items.push((Some(topic.topic_id), topic.name, sub));
    }
    let rows: Vec<_> = items
        .into_iter()
        .map(|(tid, name, sub)| {
            action_row(name, sub, theme, move |s: &mut AppState| {
                s.send(GuiCommand::SelectTopic(tid));
                s.overlay = ActiveOverlay::None;
            })
        })
        .collect();
    flex_col(rows).gap(Length::px(theme.spacing.xs))
}

fn profile_body(state: &AppState, chat_id: i64, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let profile = state.store.profile(chat_id);
    let my_edit = state.store.my_profile_edit();
    let info = match profile {
        Some(p) => {
            let mut lines = vec![p.name.clone()];
            for (k, v) in p.fields() {
                lines.push(format!("{k}: {v}"));
            }
            lines.join("\n")
        }
        None => "Loading profile…".to_owned(),
    };

    flex_col((
        label(info)
            .text_size(theme.typography.body)
            .color(theme.palette.text_primary),
        my_edit.map(|me| {
            chip_button(
                "Edit my profile".to_owned(),
                true,
                theme,
                move |s: &mut AppState| {
                    s.overlay = ActiveOverlay::EditProfile {
                        first_name: me.first_name.clone(),
                        last_name: me.last_name.clone(),
                        bio: me.bio.clone(),
                        username: me.username.clone(),
                    };
                },
            )
        }),
    ))
    .gap(Length::px(theme.spacing.md))
}

fn edit_profile_body(
    first_name: String,
    last_name: String,
    bio: String,
    username: String,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let f1 = first_name.clone();
    let l1 = last_name.clone();
    let b1 = bio.clone();
    let u1 = username.clone();

    flex_col((
        muted_label("First name".to_owned(), theme),
        text_input(first_name, |s: &mut AppState, val| {
            if let ActiveOverlay::EditProfile {
                ref mut first_name, ..
            } = s.overlay
            {
                *first_name = val;
            }
        }),
        muted_label("Last name".to_owned(), theme),
        text_input(last_name, |s: &mut AppState, val| {
            if let ActiveOverlay::EditProfile {
                ref mut last_name, ..
            } = s.overlay
            {
                *last_name = val;
            }
        }),
        chip_button(
            "Save name".to_owned(),
            true,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::ChangeProfile(ProfileChange::Name {
                    first_name: f1.clone(),
                    last_name: l1.clone(),
                }));
            },
        ),
        muted_label("Bio".to_owned(), theme),
        text_input(bio, |s: &mut AppState, val| {
            if let ActiveOverlay::EditProfile { ref mut bio, .. } = s.overlay {
                *bio = val;
            }
        }),
        chip_button(
            "Save bio".to_owned(),
            false,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::ChangeProfile(ProfileChange::Bio(b1.clone())));
            },
        ),
        muted_label("Username".to_owned(), theme),
        text_input(username, |s: &mut AppState, val| {
            if let ActiveOverlay::EditProfile {
                ref mut username, ..
            } = s.overlay
            {
                *username = val;
            }
        }),
        chip_button(
            "Save username".to_owned(),
            false,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::ChangeProfile(ProfileChange::Username(
                    u1.clone(),
                )));
            },
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(theme.spacing.xs))
}

fn sessions_body(
    sessions: Vec<tgrs_core::model::SessionEntry>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let rows: Vec<_> = sessions
        .into_iter()
        .map(|sess| {
            let id = sess.id;
            let title = if sess.is_current {
                format!("{} (current)", sess.application)
            } else {
                sess.application
            };
            let sub = format!("{} · {}", sess.device, sess.location);
            let confirm_btn = sess.is_unconfirmed.then(|| {
                chip_button(
                    "Confirm".to_owned(),
                    true,
                    theme,
                    move |s: &mut AppState| {
                        s.send(GuiCommand::ConfirmSession(id));
                    },
                )
            });
            let term_btn = (!sess.is_current).then(|| {
                chip_button(
                    "Terminate".to_owned(),
                    false,
                    theme,
                    move |s: &mut AppState| {
                        s.send(GuiCommand::TerminateSession(id));
                    },
                )
            });
            flex_row((
                flex_col((
                    label(title)
                        .text_size(theme.typography.body)
                        .color(theme.palette.text_primary),
                    muted_label(sub, theme),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .flex(1.0),
                confirm_btn,
                term_btn,
            ))
            .gap(Length::px(theme.spacing.xs))
        })
        .collect();

    flex_col((
        chip_button(
            "Terminate all other sessions".to_owned(),
            false,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::TerminateOtherSessions);
            },
        ),
        flex_col(rows).gap(Length::px(theme.spacing.sm)),
    ))
    .gap(Length::px(theme.spacing.md))
}

fn storage_body(
    usage: Option<tgrs_core::model::StorageUsage>,
    theme: Theme,
) -> Box<xilem::AnyWidgetView<AppState>> {
    let Some(usage) = usage else {
        return flex_col((muted_label("Loading storage usage…".to_owned(), theme),))
            .gap(Length::px(theme.spacing.sm))
            .boxed();
    };
    let summary = usage.summary();
    let rows: Vec<_> = usage
        .chats
        .into_iter()
        .map(|c| {
            let cid = c.chat_id;
            let name = c.name();
            let sub = c.summary();
            action_row(name, Some(sub), theme, move |s: &mut AppState| {
                s.send(GuiCommand::ClearCache(Some(cid)));
            })
        })
        .collect();

    flex_col((
        label(summary)
            .text_size(theme.typography.body)
            .color(theme.palette.text_primary),
        chip_button(
            "Clear all cache".to_owned(),
            true,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::ClearCache(None));
            },
        ),
        flex_col(rows).gap(Length::px(theme.spacing.xs)),
    ))
    .gap(Length::px(theme.spacing.sm))
    .boxed()
}

fn downloads_body(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let transfers = state.store.transfers();
    let rows: Vec<_> = transfers
        .into_iter()
        .map(|t| {
            let fid = t.file_id;
            let sub = format!(
                "{} / {} · {:?}",
                format_size(t.downloaded),
                format_size(t.size),
                t.state
            );
            flex_row((
                flex_col((
                    label(t.name)
                        .text_size(theme.typography.body)
                        .color(theme.palette.text_primary),
                    muted_label(sub, theme),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .flex(1.0),
                chip_button("Pause".to_owned(), false, theme, move |s: &mut AppState| {
                    s.send(GuiCommand::PauseDownload(fid));
                }),
                chip_button(
                    "Cancel".to_owned(),
                    false,
                    theme,
                    move |s: &mut AppState| {
                        s.send(GuiCommand::CancelDownload(fid));
                    },
                ),
            ))
            .gap(Length::px(theme.spacing.xs))
        })
        .collect();

    let is_empty = rows.is_empty();
    flex_col((
        chip_button(
            "Clear finished".to_owned(),
            false,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::ClearFinishedDownloads);
            },
        ),
        (!is_empty).then(|| flex_col(rows).gap(Length::px(theme.spacing.xs))),
        is_empty.then(|| muted_label("No active or recent downloads".to_owned(), theme)),
    ))
    .gap(Length::px(theme.spacing.sm))
}

fn blocked_body(
    blocked: Vec<tgrs_core::model::BlockedSender>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let rows: Vec<_> = blocked
        .into_iter()
        .map(|b| {
            let name = b.name.clone();
            action_row(
                name,
                Some("Click to unblock".to_owned()),
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::UnblockSender(b.clone()));
                },
            )
        })
        .collect();
    flex_col(rows).gap(Length::px(theme.spacing.xs))
}

fn privacy_body(
    settings: Option<tgrs_core::model::PrivacySettings>,
    theme: Theme,
) -> Box<xilem::AnyWidgetView<AppState>> {
    let Some(ps) = settings else {
        return flex_col((muted_label("Loading privacy settings…".to_owned(), theme),))
            .gap(Length::px(theme.spacing.xs))
            .boxed();
    };
    let show_read = ps.show_read_date;
    let rows: Vec<_> = ps
        .rules
        .into_iter()
        .map(|(setting, current)| {
            let mut next = current.clone();
            next.audience = current.audience.next(setting.audiences());
            let summary = current.summary();
            action_row(
                setting.label().to_owned(),
                Some(format!("{summary} (click to cycle)")),
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::SetPrivacyRules(setting, next.clone()));
                },
            )
        })
        .collect();

    flex_col((
        action_row(
            format!("Show read date: {}", if show_read { "On" } else { "Off" }),
            Some("Click to toggle".to_owned()),
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::SetShowReadDate(!show_read));
            },
        ),
        flex_col(rows).gap(Length::px(theme.spacing.xs)),
    ))
    .gap(Length::px(theme.spacing.sm))
    .boxed()
}

fn notification_settings_body(
    settings: Option<tgrs_core::model::NotificationSettings>,
    theme: Theme,
) -> Box<xilem::AnyWidgetView<AppState>> {
    let Some(ns) = settings else {
        return flex_col((muted_label(
            "Loading notification settings…".to_owned(),
            theme,
        ),))
        .gap(Length::px(theme.spacing.xs))
        .boxed();
    };

    let scope_rows: Vec<_> = NOTIFICATION_SCOPES
        .into_iter()
        .filter_map(|scope| {
            let sc = ns.scope(scope)?;
            let alerts = sc.alerts;
            let preview = sc.preview;
            let target = NotificationTarget::Scope(scope);
            Some(action_row(
                format!("{} chats", scope.label()),
                Some(format!(
                    "Alerts: {} · Preview: {} (click to toggle alerts)",
                    if alerts { "On" } else { "Off" },
                    if preview { "On" } else { "Off" }
                )),
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::SetNotificationOption(
                        target,
                        NotificationOption::Alerts,
                        !alerts,
                    ));
                },
            ))
        })
        .collect();

    flex_col(scope_rows)
        .gap(Length::px(theme.spacing.xs))
        .boxed()
}

fn report_body(
    chat_id: i64,
    message_id: Option<i64>,
    comment: String,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let c_submit = comment.clone();
    flex_col((
        text_input(comment, |s: &mut AppState, val| {
            if let ActiveOverlay::Report {
                ref mut comment, ..
            } = s.overlay
            {
                *comment = val;
            }
        })
        .placeholder("Optional reason / comment…"),
        chip_button(
            "Submit report".to_owned(),
            true,
            theme,
            move |s: &mut AppState| {
                let message_ids = message_id.into_iter().collect();
                s.send(GuiCommand::ReportChat {
                    chat_id,
                    message_ids,
                    reason: c_submit.clone(),
                });
                s.overlay = ActiveOverlay::None;
            },
        ),
    ))
    .gap(Length::px(theme.spacing.sm))
}

fn find_chat_body(query: String, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let q_submit = query.clone();
    flex_col((
        text_input(query, |s: &mut AppState, val| {
            if let ActiveOverlay::FindChat { ref mut query } = s.overlay {
                *query = val;
            }
        })
        .placeholder("@username")
        .on_enter(|s: &mut AppState, val| {
            let clean = val.trim().trim_start_matches('@').to_owned();
            if !clean.is_empty() {
                s.send(GuiCommand::FindPublicChat(clean));
                s.overlay = ActiveOverlay::None;
            }
        }),
        chip_button(
            "Open chat".to_owned(),
            true,
            theme,
            move |s: &mut AppState| {
                let clean = q_submit.trim().trim_start_matches('@').to_owned();
                if !clean.is_empty() {
                    s.send(GuiCommand::FindPublicChat(clean));
                    s.overlay = ActiveOverlay::None;
                }
            },
        ),
    ))
    .gap(Length::px(theme.spacing.sm))
}

fn command_guide_body(theme: Theme) -> impl WidgetView<AppState> + use<> {
    let text = "\
tgrs-gui — Xilem graphical frontend for Telegram

• Sidebar: filter chats, switch Main / Archive, find @username, open Account drawers
• Chat header: Forum Topics, Pinned messages, Search, Profile, Chat actions
• Message card: ⋯ opens Message actions (Reply, Edit, React, Forward, Pin, Copy link, Open/Save media, Delete, Report)
• Composer: Enter sends; Attach uses XDG Desktop Portal FileChooser; Paste attaches clipboard files/images; Stickers opens Sticker picker; Silent toggles silent send
• Media & links: opened through XDG Desktop Portal (OpenURI)
• Shared config: ~/.config/tgrs/config.toml ([app], [tui], [gui], [telegram], [notifications], [media], [privacy])";

    label(text)
        .text_size(theme.typography.body)
        .color(theme.palette.text_primary)
}
