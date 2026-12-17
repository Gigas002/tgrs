//! Cursor-anchored right-click context menus for chats and messages.

use gpui::{Context, Focusable, anchored, deferred, div, prelude::*, px};
use tgrs_core::model::MessageEntry;
use tgrs_gpui_ui::tokens::NightPalette;

use crate::{
    app::{TelegramApp, helpers::*},
    state::{ActiveOverlay, ContextMenu, GuiCommand},
};

impl TelegramApp {
    pub(crate) fn render_context_menu(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let menu = self.context_menu.clone()?;
        let (position, content) = match menu {
            ContextMenu::Chat { chat_id, position } => {
                let st = self.store.chat_state(chat_id);
                let is_pinned = st.as_ref().is_some_and(|s| s.is_pinned);
                let pin_lbl = if is_pinned { "Unpin chat" } else { "Pin chat" };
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
                    .when(is_pinned, |menu| {
                        menu.child(ctx_item(
                            "ctx-pin-up",
                            "Move pinned up",
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.send(GuiCommand::MovePinnedChat { chat_id, up: true });
                                this.context_menu = None;
                                cx.notify();
                            }),
                        ))
                        .child(ctx_item(
                            "ctx-pin-down",
                            "Move pinned down",
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.send(GuiCommand::MovePinnedChat { chat_id, up: false });
                                this.context_menu = None;
                                cx.notify();
                            }),
                        ))
                    })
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
                let has_spoiler = msg.as_ref().is_some_and(MessageEntry::has_spoiler);
                let spoiler_is_revealed = self.revealed_spoilers.contains(&message_id);
                let code_payload = msg.as_ref().and_then(MessageEntry::code_blocks_text);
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

                let selected_slice = self
                    .text_selection
                    .as_ref()
                    .filter(|s| s.message_id == message_id)
                    .and_then(|s| s.selected_text().map(str::to_owned));
                let quote_slice = selected_slice.clone();
                let copy_label = if selected_slice.is_some() {
                    "Copy selected text"
                } else {
                    "Copy text"
                };
                let copy_payload = selected_slice.unwrap_or_else(|| full_text.clone());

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
                        cx.listener(move |this, _, window, cx| {
                            this.reply_to = Some((message_id, preview_text.clone()));
                            this.context_menu = None;
                            let fh = this.composer_input.read(cx).focus_handle(cx);
                            window.focus(&fh, cx);
                            cx.notify();
                        }),
                    ))
                    .when_some(quote_slice, |menu, quote| {
                        menu.child(ctx_item(
                            "m-quote-reply",
                            "Quote & Reply",
                            false,
                            cx.listener(move |this, _, window, cx| {
                                let trimmed = quote.trim();
                                let snippet = if trimmed.chars().count() > 64 {
                                    let cut: String = trimmed.chars().take(64).collect();
                                    format!("“{cut}…”")
                                } else {
                                    format!("“{trimmed}”")
                                };
                                this.reply_to = Some((message_id, snippet));
                                this.text_selection = None;
                                this.context_menu = None;
                                let fh = this.composer_input.read(cx).focus_handle(cx);
                                window.focus(&fh, cx);
                                cx.notify();
                            }),
                        ))
                    })
                    .when(!copy_payload.is_empty(), |menu| {
                        menu.child(ctx_item(
                            "m-copy-text",
                            copy_label,
                            false,
                            cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    copy_payload.clone(),
                                ));
                                this.status = Some(("Copied to clipboard".to_owned(), false));
                                this.context_menu = None;
                                cx.notify();
                            }),
                        ))
                    })
                    .when_some(code_payload, |menu, code| {
                        menu.child(ctx_item(
                            "m-copy-code",
                            "Copy code",
                            false,
                            cx.listener(move |this, _, _, cx| {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    code.clone(),
                                ));
                                this.status = Some(("Copied code to clipboard".to_owned(), false));
                                this.context_menu = None;
                                cx.notify();
                            }),
                        ))
                    })
                    .when(has_spoiler, |menu| {
                        menu.child(ctx_item(
                            "m-spoiler",
                            if spoiler_is_revealed {
                                "Hide spoiler"
                            } else {
                                "Reveal spoiler"
                            },
                            false,
                            cx.listener(move |this, _, _, cx| {
                                if !this.revealed_spoilers.remove(&message_id) {
                                    this.revealed_spoilers.insert(message_id);
                                }
                                this.context_menu = None;
                                cx.notify();
                            }),
                        ))
                    })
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
                            this.overlay_input.update(cx, |i, cx| i.clear(cx));
                            this.overlay = ActiveOverlay::ForwardPicker {
                                from_chat_id: chat_id,
                                message_ids: vec![message_id],
                                send_copy: false,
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
                        "m-report",
                        "Report",
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.overlay_input.update(cx, |i, cx| i.clear(cx));
                            this.overlay = ActiveOverlay::Report {
                                chat_id,
                                message_id: Some(message_id),
                            };
                            this.context_menu = None;
                            cx.notify();
                        }),
                    ))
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
}
