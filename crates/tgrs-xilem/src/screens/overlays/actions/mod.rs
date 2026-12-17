//! Message/chat actions, forward picker, reaction picker, send-as, and report overlays.

use tgrs_tdlib::client::SendAs;
use tgrs_xilem_ui::{
    atoms::{button::chip_button, label::muted_label},
    molecules::action_row::action_row,
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::layout::Length,
    style::Style,
    view::{flex_col, flex_row, text_input},
};

use crate::state::{ActiveOverlay, AppState, GuiCommand};

pub fn message_actions_body(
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
    let code_text = entry.as_ref().and_then(|m| m.code_blocks_text());
    let edit_text = preview.clone();
    let copy_text = preview.clone();

    flex_col((
        action_row("Reply".to_owned(), None, theme, move |s: &mut AppState| {
            s.reply_to = Some((message_id, preview.clone()));
            s.editing_message_id = None;
            s.overlay = ActiveOverlay::None;
        }),
        (!copy_text.is_empty()).then(|| {
            action_row(
                "Copy text".to_owned(),
                None,
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::CopyText(copy_text.clone()));
                    s.overlay = ActiveOverlay::None;
                },
            )
        }),
        code_text.map(|code| {
            action_row(
                "Copy code".to_owned(),
                None,
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::CopyText(code.clone()));
                    s.overlay = ActiveOverlay::None;
                },
            )
        }),
        action_row(
            "Select".to_owned(),
            Some("Multi-select messages for copy/forward/delete".to_owned()),
            theme,
            move |s: &mut AppState| {
                s.selected_messages.insert(message_id);
                s.overlay = ActiveOverlay::None;
            },
        ),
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
                    message_ids: vec![message_id],
                    filter: String::new(),
                    send_copy: false,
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
                s.send(GuiCommand::DeleteMessages {
                    chat_id,
                    message_ids: vec![message_id],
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
                s.send(GuiCommand::DeleteMessages {
                    chat_id,
                    message_ids: vec![message_id],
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

pub fn chat_actions_body(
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
        is_pinned.then(|| {
            action_row(
                "Move pinned up".to_owned(),
                None,
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::MovePinnedChat { chat_id, up: true });
                    s.overlay = ActiveOverlay::None;
                },
            )
        }),
        is_pinned.then(|| {
            action_row(
                "Move pinned down".to_owned(),
                None,
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::MovePinnedChat { chat_id, up: false });
                    s.overlay = ActiveOverlay::None;
                },
            )
        }),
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

pub fn forward_picker_body(
    state: &AppState,
    from_chat_id: i64,
    message_ids: Vec<i64>,
    filter: String,
    send_copy: bool,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let q = filter.trim().to_ascii_lowercase();
    let rows: Vec<_> = state
        .store
        .chat_list()
        .into_iter()
        .filter(|c| q.is_empty() || c.chat_name.to_ascii_lowercase().contains(&q))
        .take(40)
        .map(|c| {
            let to_id = c.chat_id;
            let ids = message_ids.clone();
            action_row(c.chat_name, None, theme, move |s: &mut AppState| {
                s.send(GuiCommand::ForwardMessages {
                    from_chat_id,
                    message_ids: ids.clone(),
                    to_chat_id: to_id,
                    send_copy,
                });
                s.selected_messages.clear();
                s.overlay = ActiveOverlay::None;
            })
        })
        .collect();
    flex_col((
        text_input(filter, |s: &mut AppState, val| {
            if let ActiveOverlay::ForwardPicker { ref mut filter, .. } = s.overlay {
                *filter = val;
            }
        })
        .placeholder("Search destination chat…"),
        chip_button(
            if send_copy {
                "✓ Hide sender name (send as copy)".to_owned()
            } else {
                "Hide sender name (send as copy)".to_owned()
            },
            send_copy,
            theme,
            |s: &mut AppState| {
                if let ActiveOverlay::ForwardPicker {
                    ref mut send_copy, ..
                } = s.overlay
                {
                    *send_copy = !*send_copy;
                }
            },
        ),
        flex_col(rows).gap(Length::px(theme.spacing.xs)),
    ))
    .gap(Length::px(theme.spacing.sm))
}

pub fn reaction_picker_body(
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

pub fn send_as_body(
    paths: Vec<String>,
    caption: String,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let any_photo = paths.iter().any(tgrs_app::photo::can_send_as_photo);
    let p1 = paths.clone();
    let p2 = paths.clone();
    let c1 = caption.clone();
    let c2 = caption.clone();
    let list = paths.join("\n");
    flex_col((
        muted_label(list, theme),
        text_input(caption, |s: &mut AppState, val| {
            if let ActiveOverlay::SendAsPrompt {
                ref mut caption, ..
            } = s.overlay
            {
                *caption = val;
            }
        })
        .font(theme.font_family())
        .placeholder("Optional caption…"),
        flex_row((
            any_photo.then(|| {
                chip_button(
                    "Send as Photos".to_owned(),
                    true,
                    theme,
                    move |s: &mut AppState| {
                        s.send(GuiCommand::SendFiles {
                            paths: p1.clone(),
                            send_as: SendAs::Photos,
                            caption: c1.trim().to_owned(),
                        });
                        s.overlay = ActiveOverlay::None;
                    },
                )
            }),
            chip_button(
                "Send as Files".to_owned(),
                !any_photo,
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::SendFiles {
                        paths: p2.clone(),
                        send_as: SendAs::Files,
                        caption: c2.trim().to_owned(),
                    });
                    s.overlay = ActiveOverlay::None;
                },
            ),
        ))
        .gap(Length::px(theme.spacing.sm)),
    ))
    .gap(Length::px(theme.spacing.md))
}

pub fn report_body(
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
