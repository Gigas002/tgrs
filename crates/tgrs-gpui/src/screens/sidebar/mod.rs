//! The folders rail, the chat list and a forum's topic list, drawn from the session's
//! [`ChatListVm`](tgrs_app::session::view_model::chat_list::ChatListVm).

use std::rc::Rc;

use gpui::{
    Context, Div, MouseButton, MouseDownEvent, ObjectFit, div, img, prelude::*, px, rgb, svg,
    uniform_list,
};
use tgrs_app::session::{
    Action, Menu, Open,
    view_model::chat_list::{ChatRowVm, TopicListVm},
};
use tgrs_gpui_ui::{
    atoms::avatar::{avatar_circle, avatar_color},
    tokens::NightPalette,
};

use crate::app::{TelegramApp, helpers::*};

/// The glyph drawn for a folder icon name, until the icons come from `assets/`.
fn folder_glyph(icon: &str) -> &'static str {
    match icon {
        "folder_unread" => "●",
        "folder_personal" => "👤",
        "folder_groups" => "👥",
        "folder_channels" => "📢",
        "folder_archive" => "📦",
        _ => "💬",
    }
}

fn badge(text: String, bg: gpui::Rgba, fg: gpui::Rgba) -> Div {
    div()
        .flex_shrink_0()
        .px(px(6.))
        .py(px(1.))
        .rounded(px(10.))
        .bg(bg)
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(fg)
        .child(text)
}

fn unread_badge(count: i32, selected: bool, muted: bool) -> Div {
    let (bg, fg) = if selected {
        (rgb(0xFFFFFF), NightPalette::surface_selected())
    } else if muted {
        (NightPalette::badge_muted(), rgb(0xFFFFFF))
    } else {
        (NightPalette::badge_unread(), rgb(0xFFFFFF))
    };
    badge(count.to_string(), bg, fg)
}

fn row_colors(selected: bool) -> (gpui::Rgba, gpui::Rgba) {
    if selected {
        (
            NightPalette::surface_selected(),
            NightPalette::surface_selected_hover(),
        )
    } else {
        (NightPalette::surface(), NightPalette::surface_hover())
    }
}

fn meta_color(selected: bool) -> gpui::Rgba {
    if selected {
        NightPalette::meta_out()
    } else {
        NightPalette::text_secondary()
    }
}

impl TelegramApp {
    pub(crate) fn render_sidebar(&mut self, cx: &mut Context<Self>) -> Div {
        let sidebar_w = self.settings.gui.sidebar_width as f32;
        let vm = self.session.chat_list_vm();
        if let Some(topics) = vm.topics {
            return self.render_forum_topics_sidebar(sidebar_w, topics, cx);
        }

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
                vm.menu_open,
                cx.listener(|this, _, _, cx| this.dispatch(Action::Open(Open::MainMenu), cx)),
            ))
            .children(vm.folders.into_iter().map(|f| {
                let active = f.active;
                let folder = f.folder;
                let fg = if active {
                    NightPalette::accent_text()
                } else {
                    NightPalette::text_secondary()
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
                        this.dispatch(Action::SetFolder(folder), cx);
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
                    .child(div().text_sm().text_color(fg).child(folder_glyph(f.icon)))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(if active {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::NORMAL
                            })
                            .text_color(fg)
                            .child(f.label),
                    )
                    .when(f.unread > 0, |el| {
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
                                .child(f.unread.to_string()),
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
                    .child(self.inputs.chat_filter.clone()),
            );

        let chats: Rc<Vec<ChatRowVm>> = Rc::new(vm.chats);
        let chat_count = chats.len();
        let chat_list = uniform_list(
            "sidebar-chats",
            chat_count,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                if let Some(action) = this.session.chat_shown(range.end) {
                    let entity = cx.entity();
                    cx.defer(move |cx| entity.update(cx, |this, cx| this.dispatch(action, cx)));
                }
                range
                    .filter_map(|idx| chats.get(idx).map(|c| chat_row(idx, c, cx)))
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

    fn render_forum_topics_sidebar(
        &mut self,
        sidebar_w: f32,
        vm: TopicListVm,
        cx: &mut Context<Self>,
    ) -> Div {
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
                        this.dispatch(Action::CloseForumTopics, cx);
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
                            .child(vm.title),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(NightPalette::text_secondary())
                            .child(vm.subtitle),
                    ),
            );

        let (bg, hover_bg) = row_colors(vm.all_selected);
        let all_row = div()
            .id("topic-all")
            .h(px(54.))
            .w_full()
            .px(px(10.))
            .flex()
            .items_center()
            .gap(px(11.))
            .bg(bg)
            .hover(move |s| s.bg(hover_bg))
            .cursor_pointer()
            .on_click(cx.listener(|this, _, _, cx| {
                this.dispatch(Action::SelectTopic(None), cx);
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

        let topic_rows = vm.topics.into_iter().map(|t| {
            let tid = t.topic_id;
            let selected = t.selected;
            let (bg, hover_bg) = row_colors(selected);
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
                    this.dispatch(Action::SelectTopic(Some(tid)), cx);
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
                                        .text_color(meta_color(selected))
                                        .child(t.time),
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
                                        .text_color(meta_color(selected))
                                        .child(t.snippet),
                                )
                                .when(t.unread > 0, |row| {
                                    row.child(unread_badge(t.unread, selected, t.muted))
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

/// One row of the chat list.
fn chat_row(idx: usize, c: &ChatRowVm, cx: &mut Context<TelegramApp>) -> gpui::Stateful<Div> {
    let cid = c.chat_id;
    let selected = c.selected;
    let (bg, hover_bg) = row_colors(selected);
    let avatar = match &c.avatar {
        Some(path) => div()
            .size(px(44.))
            .flex_shrink_0()
            .rounded_full()
            .overflow_hidden()
            .child(
                img(path.clone())
                    .size(px(44.))
                    .rounded_full()
                    .object_fit(ObjectFit::Cover),
            ),
        None => avatar_circle(
            c.initials.clone(),
            avatar_color(c.avatar_seed),
            44.0,
            c.online,
        ),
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
            cx.listener(move |this, _, _, cx| this.dispatch(Action::OpenChat(cid), cx)),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                this.open_menu(Menu::Chat { chat_id: cid }, ev.position, cx);
            }),
        )
        .child(avatar)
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
                                .child(c.name.clone()),
                        )
                        .child(
                            div()
                                .flex_shrink_0()
                                .text_xs()
                                .text_color(meta_color(selected))
                                .child(format!("{}{}", c.read.prefix(), c.time)),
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
                                .when(c.has_draft, |d| {
                                    d.child(
                                        div()
                                            .flex_shrink_0()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::MEDIUM)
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
                                        .text_color(if selected {
                                            NightPalette::text_primary()
                                        } else {
                                            NightPalette::text_secondary()
                                        })
                                        .child(c.snippet.clone()),
                                ),
                        )
                        .when(c.unread_mentions > 0, |row| {
                            row.child(badge(
                                "@".to_owned(),
                                NightPalette::badge_unread(),
                                rgb(0xFFFFFF),
                            ))
                        })
                        .when(c.unread > 0, |row| {
                            row.child(unread_badge(c.unread, selected, c.muted))
                        })
                        .when(c.unread == 0 && c.pinned, |row| {
                            row.child(
                                svg()
                                    .path("icons/pin.svg")
                                    .size(px(14.))
                                    .text_color(meta_color(selected)),
                            )
                        }),
                ),
        )
}
