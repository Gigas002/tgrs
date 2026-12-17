//! Side-drawer overlays (main menu, search, pins, profile/shared media, account settings).

use gpui::{Context, Div, ObjectFit, div, img, prelude::*, px, rgb};
use tgrs_core::model::{
    MediaKind, MessageEntry, NotificationOption, NotificationTarget, ProfileField,
    SharedMediaFilter, format_short_timestamp, format_size,
};
use tgrs_gpui_ui::{
    atoms::avatar::{avatar_circle, avatar_color, initials_of},
    tokens::NightPalette,
};
use tgrs_tdlib::client::SendAs;

use crate::{
    app::{TelegramApp, helpers::*},
    state::{ActiveOverlay, GuiCommand, NOTIFICATION_SCOPES},
};

impl TelegramApp {
    pub(crate) fn render_overlay_drawer(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let (title, body): (&str, Div) = match self.overlay.clone() {
            ActiveOverlay::None => return None,
            ActiveOverlay::MainMenu => (
                "Menu",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .child(drawer_row(
                        "Edit profile",
                        "Change first name, last name, bio, or @username",
                        cx.listener(|this, _, _, cx| {
                            let me_id = this.store.me();
                            let first = this
                                .store
                                .users()
                                .get(&me_id)
                                .map(|u| u.first_name.clone())
                                .unwrap_or_default();
                            this.overlay_input
                                .update(cx, |i, cx| i.set_value(first, cx));
                            this.overlay = ActiveOverlay::EditProfile {
                                field: ProfileField::FirstName,
                            };
                            cx.notify();
                        }),
                    ))
                    .child(drawer_row(
                        "Search all chats",
                        "Search messages globally across every chat",
                        cx.listener(|this, _, _, cx| {
                            this.overlay_input.update(cx, |i, cx| i.clear(cx));
                            this.overlay = ActiveOverlay::GlobalSearch {
                                results: Vec::new(),
                            };
                            cx.notify();
                        }),
                    ))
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
                    ))
                    .child(drawer_row(
                        "Shortcuts & guide",
                        "Keyboard and mouse reference",
                        cx.listener(|this, _, _, cx| {
                            this.overlay = ActiveOverlay::CommandGuide;
                            cx.notify();
                        }),
                    )),
            ),
            ActiveOverlay::Report {
                chat_id,
                message_id,
            } => (
                "Report",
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
                    .child(drawer_row(
                        "Submit report",
                        "Send report to Telegram",
                        cx.listener(move |this, _, _, cx| {
                            let comment = this.overlay_input.read(cx).value().to_owned();
                            this.send(GuiCommand::Report {
                                chat_id,
                                message_id,
                                comment,
                            });
                            this.overlay = ActiveOverlay::None;
                            cx.notify();
                        }),
                    )),
            ),
            ActiveOverlay::CommandGuide => (
                "Shortcuts & Guide",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .text_sm()
                    .text_color(NightPalette::text_primary())
                    .child("Enter — Send message / Shift+Enter — Newline")
                    .child("Ctrl+B / Ctrl+I — Bold (**text**) / Italic (__text__)")
                    .child("Ctrl+Shift+X / M / P — Strike (~~) / Code (`) / Spoiler (||)")
                    .child("Ctrl+V — Paste text, clipboard image, or copied files")
                    .child("Drag & drop files onto chat — Send media/files with optional caption")
                    .child("↑ (empty composer) — Edit last outgoing message")
                    .child("Ctrl+C — Copy highlighted text or selected messages")
                    .child("Ctrl+F — Search messages in current chat")
                    .child("Ctrl+K — Focus sidebar chat search")
                    .child("Alt+↑/↓ or Ctrl+PgUp/PgDn — Previous / Next chat")
                    .child("Ctrl+Shift+↑/↓ — Previous / Next folder rail item")
                    .child("Ctrl+1..8 — Open pinned chat 1..8 · Ctrl+0 Saved · Ctrl+9 Archive")
                    .child("Ctrl+R — Toggle chat read/unread")
                    .child("Esc — Close popover, drawer, reply, or selection")
                    .child("Drag inside bubble — Select text; right-click for Quote & Reply")
                    .child("Double-click message row — Quick reply")
                    .child("Click reply quote — Jump to original; click ↩ (Ctrl+Click ↓ for bottom)")
                    .child("Right-click chat or message — Context menu & reactions")
                    .child("Ctrl+Click or drag across rows — Multi-select for copy/forward/delete")
                    .child("@gif / @pic / @vid <query> — Inline bot results")
                    .child("Config — ~/.config/tgrs/config.toml (shared with tgrs-ratatui & tgrs-xilem)"),
            ),
            ActiveOverlay::EditProfile { field } => {
                let me_id = self.store.me();
                let me = self.store.users().get(&me_id).cloned();
                let field_tabs = div()
                    .flex()
                    .flex_wrap()
                    .gap(px(4.))
                    .children(ProfileField::ALL.into_iter().map(|f| {
                        let active = f == field;
                        let preset = me.as_ref().map(|u| match f {
                            ProfileField::FirstName => u.first_name.clone(),
                            ProfileField::LastName => u.last_name.clone(),
                            ProfileField::Bio => String::new(),
                            ProfileField::Username => u
                                .usernames
                                .as_ref()
                                .map(|un| un.editable_username.clone())
                                .unwrap_or_default(),
                        });
                        div()
                            .id(("prof-field", f as usize))
                            .px(px(8.))
                            .py(px(4.))
                            .rounded(px(6.))
                            .bg(if active {
                                NightPalette::accent()
                            } else {
                                NightPalette::surface_elevated()
                            })
                            .text_xs()
                            .text_color(if active {
                                rgb(0xffffff)
                            } else {
                                NightPalette::text_secondary()
                            })
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.overlay_input
                                    .update(cx, |i, cx| i.set_value(preset.clone().unwrap_or_default(), cx));
                                this.overlay = ActiveOverlay::EditProfile { field: f };
                                cx.notify();
                            }))
                            .child(f.label())
                    }));
                (
                    "Edit profile",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(10.))
                        .child(field_tabs)
                        .child(
                            div()
                                .px(px(10.))
                                .py(px(7.))
                                .rounded(px(8.))
                                .bg(NightPalette::surface_elevated())
                                .text_sm()
                                .child(self.overlay_input.clone()),
                        )
                        .child(drawer_row(
                            &format!("Save {}", field.label().to_lowercase()),
                            "Press Enter or click to update Telegram profile",
                            cx.listener(move |this, _, _, cx| {
                                let val = this.overlay_input.read(cx).value().to_owned();
                                this.submit_profile_edit(field, val, cx);
                            }),
                        )),
                )
            }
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
                        let mid = m.id();
                        drawer_row(
                            m.pinned_strip_preview(60),
                            format_short_timestamp(m.timestamp()),
                            cx.listener(move |this, _, _, cx| {
                                this.jump_to_message(mid, cx);
                            }),
                        )
                    })),
            ),
            ActiveOverlay::GlobalSearch { results } => (
                "Search all chats",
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
                    .children(results.into_iter().map(|hit| {
                        let cid = hit.chat_id;
                        let mid = hit.message.id();
                        let subtitle = format!(
                            "{} · {}",
                            hit.chat_title,
                            format_short_timestamp(hit.message.timestamp())
                        );
                        drawer_row(
                            hit.message.pinned_strip_preview(60),
                            subtitle,
                            cx.listener(move |this, _, _, cx| {
                                this.overlay = ActiveOverlay::None;
                                if cid == this.store.open_chat_id_i64() {
                                    this.jump_to_message(mid, cx);
                                } else {
                                    this.pending_jump = Some((cid, mid));
                                    this.open_chat(cid, cx);
                                }
                            }),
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
                        let mid = m.id();
                        drawer_row(
                            m.pinned_strip_preview(70),
                            format_short_timestamp(m.timestamp()),
                            cx.listener(move |this, _, _, cx| {
                                this.jump_to_message(mid, cx);
                            }),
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
                    })
                    .child({
                        let st = self.store.chat_state(chat_id);
                        let is_muted = st.as_ref().is_some_and(|s| s.is_muted);
                        let is_pinned = st.as_ref().is_some_and(|s| s.is_pinned);
                        let is_archived = st.as_ref().is_some_and(|s| s.is_archived);
                        div()
                            .pt(px(6.))
                            .flex()
                            .flex_wrap()
                            .gap(px(6.))
                            .child(
                                div()
                                    .id("prof-mute")
                                    .px(px(10.))
                                    .py(px(4.))
                                    .rounded(px(6.))
                                    .bg(NightPalette::surface_elevated())
                                    .hover(|s| s.bg(NightPalette::surface_hover()))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(NightPalette::text_primary())
                                    .on_click(cx.listener(move |this, _, _, _| {
                                        this.send(GuiCommand::ToggleMute(chat_id));
                                    }))
                                    .child(if is_muted { "Unmute" } else { "Mute" }),
                            )
                            .child(
                                div()
                                    .id("prof-pin")
                                    .px(px(10.))
                                    .py(px(4.))
                                    .rounded(px(6.))
                                    .bg(NightPalette::surface_elevated())
                                    .hover(|s| s.bg(NightPalette::surface_hover()))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(NightPalette::text_primary())
                                    .on_click(cx.listener(move |this, _, _, _| {
                                        this.send(GuiCommand::TogglePinChat(chat_id));
                                    }))
                                    .child(if is_pinned { "Unpin" } else { "Pin" }),
                            )
                            .child(
                                div()
                                    .id("prof-archive")
                                    .px(px(10.))
                                    .py(px(4.))
                                    .rounded(px(6.))
                                    .bg(NightPalette::surface_elevated())
                                    .hover(|s| s.bg(NightPalette::surface_hover()))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(NightPalette::text_primary())
                                    .on_click(cx.listener(move |this, _, _, _| {
                                        this.send(GuiCommand::ToggleArchive(chat_id));
                                    }))
                                    .child(if is_archived { "Unarchive" } else { "Archive" }),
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

                let members = self.store.chat_members_preview(chat_id);
                let members_section = (!members.is_empty()).then(|| {
                    div()
                        .mt(px(12.))
                        .pt(px(10.))
                        .border_t_1()
                        .border_color(NightPalette::border())
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(NightPalette::accent_text())
                                .child(format!("MEMBERS · {}", members.len())),
                        )
                        .children(members.into_iter().map(|m| {
                            div()
                                .py(px(4.))
                                .flex()
                                .items_center()
                                .gap(px(10.))
                                .child(avatar_circle(
                                    initials_of(&m.name),
                                    avatar_color(m.user_id),
                                    34.0,
                                    m.is_online,
                                ))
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
                                                .text_xs()
                                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                                .text_color(NightPalette::text_primary())
                                                .child(m.name),
                                        )
                                        .when(!m.status.is_empty(), |col| {
                                            col.child(
                                                div()
                                                    .text_xs()
                                                    .text_color(if m.is_online {
                                                        NightPalette::accent_text()
                                                    } else {
                                                        NightPalette::text_secondary()
                                                    })
                                                    .child(m.status),
                                            )
                                        }),
                                )
                                .when_some(m.role, |row, role| {
                                    row.child(
                                        div()
                                            .text_xs()
                                            .text_color(NightPalette::accent_text())
                                            .child(role),
                                    )
                                })
                        }))
                });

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
                        })
                        .children(members_section),
                )
            }
            ActiveOverlay::ForwardPicker {
                from_chat_id,
                message_ids,
                send_copy,
            } => {
                let query = self.overlay_input.read(cx).value().trim().to_lowercase();
                let mids_toggle = message_ids.clone();
                let filtered: Vec<_> = self
                    .cached_chats
                    .iter()
                    .filter(|c| query.is_empty() || c.chat_name.to_lowercase().contains(&query))
                    .take(50)
                    .cloned()
                    .collect();
                (
                    "Forward to…",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(6.))
                        .child(
                            div()
                                .px(px(10.))
                                .py(px(7.))
                                .rounded(px(8.))
                                .bg(NightPalette::surface_elevated())
                                .text_sm()
                                .child(self.overlay_input.clone()),
                        )
                        .child(drawer_row(
                            if send_copy {
                                "☑ Hide sender name (send as copy)"
                            } else {
                                "☐ Hide sender name (send as copy)"
                            },
                            "Click to toggle forwarding without author header",
                            cx.listener(move |this, _, _, cx| {
                                this.overlay = ActiveOverlay::ForwardPicker {
                                    from_chat_id,
                                    message_ids: mids_toggle.clone(),
                                    send_copy: !send_copy,
                                };
                                cx.notify();
                            }),
                        ))
                        .children(filtered.into_iter().map(|c| {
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
                                        send_copy,
                                    });
                                    this.overlay = ActiveOverlay::None;
                                    cx.notify();
                                }),
                            )
                        })),
                )
            }
            ActiveOverlay::SendAsPrompt { paths } => {
                let any_photo = paths.iter().any(tgrs_app::photo::can_send_as_photo);
                let file_names: Vec<String> = paths
                    .iter()
                    .take(6)
                    .map(|p| {
                        std::path::Path::new(p)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(p)
                            .to_owned()
                    })
                    .collect();
                let extra = paths.len().saturating_sub(file_names.len());
                let p1 = paths.clone();
                let p2 = paths;
                (
                    "Send media",
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(8.))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap(px(2.))
                                .text_xs()
                                .text_color(NightPalette::text_secondary())
                                .children(file_names.into_iter().map(|name| div().child(name)))
                                .when(extra > 0, |col| col.child(format!("+{extra} more file(s)"))),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(NightPalette::text_secondary())
                                .child("Optional caption:"),
                        )
                        .child(
                            div()
                                .px(px(10.))
                                .py(px(7.))
                                .rounded(px(8.))
                                .bg(NightPalette::surface_elevated())
                                .text_sm()
                                .child(self.overlay_input.clone()),
                        )
                        .when(any_photo, |col| {
                            col.child(drawer_row(
                                "Send as compressed photo",
                                "Fast inline preview",
                                cx.listener(move |this, _, _, cx| {
                                    let caption =
                                        this.overlay_input.read(cx).value().trim().to_owned();
                                    this.send(GuiCommand::SendFiles {
                                        paths: p1.clone(),
                                        send_as: SendAs::Photos,
                                        caption,
                                    });
                                    this.overlay = ActiveOverlay::None;
                                    cx.notify();
                                }),
                            ))
                        })
                        .child(drawer_row(
                            "Send as original file",
                            "No compression",
                            cx.listener(move |this, _, _, cx| {
                                let caption = this.overlay_input.read(cx).value().trim().to_owned();
                                this.send(GuiCommand::SendFiles {
                                    paths: p2.clone(),
                                    send_as: SendAs::Files,
                                    caption,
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
