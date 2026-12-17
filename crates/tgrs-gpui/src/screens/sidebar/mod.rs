//! Sidebar chat list and forum topic list screens.

use gpui::{
    Context, Div, MouseButton, MouseDownEvent, ObjectFit, div, img, prelude::*, px, rgb, svg,
    uniform_list,
};
use tgrs_core::model::{ChatFolderFilter, TdMessageSender, format_short_timestamp};
use tgrs_gpui_ui::{
    atoms::avatar::{avatar_circle, avatar_color, initials_of},
    tokens::NightPalette,
};

use crate::{
    app::{TelegramApp, helpers::*},
    state::{ActiveOverlay, ContextMenu, GuiCommand},
};

impl TelegramApp {
    pub(crate) fn render_sidebar(&mut self, cx: &mut Context<Self>) -> Div {
        let sidebar_w = self.settings.gui.sidebar_width as f32;
        let open_chat_id = self.store.open_chat_id_i64();
        if self.forum_sidebar_chat_id == Some(open_chat_id)
            && open_chat_id != 0
            && self.store.open_chat_is_forum()
        {
            return self.render_forum_topics_sidebar(sidebar_w, open_chat_id, cx);
        }
        let chat_count = self.cached_chats.len();

        let all_chats = self.store.chat_list();
        let archived_chats = self.store.archived_chat_list();
        let folder_unread = |folder: ChatFolderFilter| -> i32 {
            let list = if folder == ChatFolderFilter::Archived {
                &archived_chats
            } else {
                &all_chats
            };
            list.iter()
                .filter(|c| folder == ChatFolderFilter::Archived || folder.matches(c))
                .filter(|c| c.unread_count > 0 || c.is_marked_as_unread)
                .count() as i32
        };

        // 68px official Telegram Desktop vertical Folders Rail (#0E1621)
        let folders_rail = div()
            .w(px(68.))
            .flex_shrink_0()
            .h_full()
            .bg(NightPalette::bg())
            .border_r_1()
            .border_color(NightPalette::border())
            .flex()
            .flex_col()
            .items_center()
            .py(px(10.))
            .gap(px(4.))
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
            .children(ChatFolderFilter::ALL.into_iter().map(|folder| {
                let active = self.active_folder == folder;
                let unread = folder_unread(folder);
                let glyph = match folder {
                    ChatFolderFilter::All => "💬",
                    ChatFolderFilter::Unread => "●",
                    ChatFolderFilter::Personal => "👤",
                    ChatFolderFilter::Groups => "👥",
                    ChatFolderFilter::Channels => "📢",
                    ChatFolderFilter::Archived => "📦",
                };
                div()
                    .id(("rail-folder", folder as usize))
                    .relative()
                    .w(px(58.))
                    .py(px(7.))
                    .rounded(px(10.))
                    .bg(if active {
                        NightPalette::surface_elevated()
                    } else {
                        NightPalette::bg()
                    })
                    .hover(|s| s.bg(NightPalette::surface_hover()))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(2.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if this.active_folder != folder {
                            this.active_folder = folder;
                            this.refresh_sidebar_cache(cx);
                        }
                    }))
                    .when(active, |el| {
                        el.child(
                            div()
                                .absolute()
                                .left(px(-5.))
                                .top(px(10.))
                                .w(px(3.))
                                .h(px(28.))
                                .rounded(px(2.))
                                .bg(NightPalette::accent_text()),
                        )
                    })
                    .child(
                        div()
                            .text_sm()
                            .text_color(if active {
                                NightPalette::accent_text()
                            } else {
                                NightPalette::text_secondary()
                            })
                            .child(glyph),
                    )
                    .child(
                        div()
                            .text_xs()
                            .font_weight(if active {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::NORMAL
                            })
                            .text_color(if active {
                                NightPalette::accent_text()
                            } else {
                                NightPalette::text_secondary()
                            })
                            .child(folder.label()),
                    )
                    .when(unread > 0, |el| {
                        el.child(
                            div()
                                .absolute()
                                .top(px(3.))
                                .right(px(3.))
                                .px(px(5.))
                                .py(px(1.))
                                .rounded(px(8.))
                                .bg(if active {
                                    NightPalette::badge_unread()
                                } else {
                                    NightPalette::badge_muted()
                                })
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(rgb(0xFFFFFF))
                                .child(unread.to_string()),
                        )
                    })
            }));

        let top_bar = div()
            .h(px(54.))
            .flex()
            .items_center()
            .gap(px(8.))
            .px(px(12.))
            .border_b_1()
            .border_color(NightPalette::border())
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
                        let me_id = this.store.me();
                        let (last_text, last_time, last_check) = c
                            .last_message
                            .as_ref()
                            .map(|m| {
                                let is_out = matches!(
                                    m.sender(),
                                    TdMessageSender::User(uid) if uid == me_id
                                );
                                let check = if is_out {
                                    if c.last_read_outbox_message_id.is_some_and(|r| r >= m.id()) {
                                        "✓✓ "
                                    } else {
                                        "✓ "
                                    }
                                } else {
                                    ""
                                };
                                (
                                    m.pinned_strip_preview(32),
                                    format_short_timestamp(m.timestamp()),
                                    check,
                                )
                            })
                            .unwrap_or_default();
                        let has_draft = !draft.is_empty();
                        let snippet = if has_draft { draft } else { last_text };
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
                                    avatar_circle(
                                        initials_of(&c.chat_name),
                                        avatar_color(cid),
                                        44.0,
                                        c.is_online,
                                    )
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
                                                    .child(format!("{last_check}{last_time}")),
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
                                                    .flex()
                                                    .items_center()
                                                    .gap(px(4.))
                                                    .overflow_hidden()
                                                    .when(has_draft, |d| {
                                                        d.child(
                                                            div()
                                                                .flex_shrink_0()
                                                                .text_xs()
                                                                .font_weight(
                                                                    gpui::FontWeight::MEDIUM,
                                                                )
                                                                .text_color(NightPalette::danger())
                                                                .child("Draft:"),
                                                        )
                                                    })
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
                                                    ),
                                            )
                                            .when(c.unread_mention_count > 0, |row| {
                                                row.child(
                                                    div()
                                                        .flex_shrink_0()
                                                        .px(px(5.))
                                                        .py(px(1.))
                                                        .rounded(px(10.))
                                                        .bg(NightPalette::badge_unread())
                                                        .text_xs()
                                                        .font_weight(gpui::FontWeight::BOLD)
                                                        .text_color(rgb(0xFFFFFF))
                                                        .child("@"),
                                                )
                                            })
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

        let list_col = div()
            .w(px(sidebar_w))
            .flex_shrink_0()
            .h_full()
            .flex()
            .flex_col()
            .bg(NightPalette::surface())
            .border_r_1()
            .border_color(NightPalette::border())
            .child(top_bar)
            .child(chat_list);

        div()
            .flex_shrink_0()
            .h_full()
            .flex()
            .child(folders_rail)
            .child(list_col)
    }

    pub(crate) fn render_forum_topics_sidebar(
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
}
