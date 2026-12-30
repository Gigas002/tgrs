//! The folders rail, the chat list and a forum's topic list, drawn from the session's
//! [`ChatListVm`](tgrs_app::session::view_model::chat_list::ChatListVm).

use std::rc::Rc;
use tgrs_i18n::t;

use gpui::{
    Context, Div, MouseButton, MouseDownEvent, ObjectFit, Window, div, img, prelude::*, px,
    relative, uniform_list,
};
use gpui_component::scroll::ScrollableElement;
use tgrs_app::{
    session::{
        Action, Menu,
        view_model::chat_list::{ChatRowVm, TopicListVm},
    },
    theme::panels::{Panel, Side},
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{
        avatar::avatar_circle,
        button::{icon, icon_button},
        tag::{badge, unread_badge, unread_colors},
        text_box::search_box,
    },
    tokens::{Control, Lettered, NightPalette, Outlined, Size, Typeface},
};

use super::beside;
use crate::app::TelegramApp;

/// Behind a row, and that under the pointer.
fn row_colors(selected: bool) -> (gpui::Rgba, gpui::Rgba) {
    let style = Control::ChatRow.style();
    if selected {
        (
            NightPalette::surface_selected(),
            NightPalette::surface_selected_hover(),
        )
    } else {
        (
            style.background.unwrap_or_else(NightPalette::surface),
            style.hover.unwrap_or_else(NightPalette::surface_hover),
        )
    }
}

/// The color of a chat's name.
fn name_color(selected: bool) -> gpui::Rgba {
    let own = Control::ChatRow.style().foreground;
    own.filter(|_| !selected)
        .unwrap_or_else(NightPalette::text_primary)
}

/// The color of the time in a row.
fn time_color(selected: bool) -> gpui::Rgba {
    if selected {
        NightPalette::meta_out()
    } else {
        NightPalette::text_date()
    }
}

/// A row of a chat or a topic, with what the theme sets for one.
fn row(id: impl Into<gpui::ElementId>, selected: bool) -> gpui::Stateful<Div> {
    let style = Control::ChatRow.style();
    let [x, y] = style.padding.unwrap_or([px(10.), Size::sm()]);
    let (bg, hover_bg) = row_colors(selected);
    div()
        .id(id)
        .h(px(46.) + y * 2.)
        .w_full()
        .flex_shrink_0()
        .px(x)
        .rounded(style.radius.unwrap_or_default())
        .outlined(&style)
        .flex()
        .items_center()
        .gap(px(11.))
        .bg(bg)
        .hover(move |s| s.bg(hover_bg))
        .cursor_pointer()
}

fn meta_color(selected: bool) -> gpui::Rgba {
    if selected {
        NightPalette::meta_out()
    } else {
        NightPalette::text_secondary()
    }
}

impl TelegramApp {
    /// Interactive 4px column-resize splitter handle.
    fn render_splitter(
        &self,
        panel: Panel,
        side: Side,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        div()
            .id(("splitter", panel as usize * 8 + side as usize))
            .w(px(4.))
            .flex_shrink_0()
            .h_full()
            .bg(NightPalette::surface())
            .hover(|s| s.bg(NightPalette::accent()))
            .cursor_col_resize()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, _, cx| {
                    if event.click_count >= 2 {
                        this.resizing = None;
                        this.dispatch(Action::ResetPanelSizes, cx);
                    } else {
                        let start_w = this.session.panel_width(&this.settings.theme.panels, panel);
                        this.resizing = Some((panel, side, f32::from(event.position.x), start_w));
                    }
                }),
            )
    }

    /// The panels at the left or right `side` of the window, from its edge inwards.
    pub(crate) fn render_beside(
        &mut self,
        side: Side,
        viewport_width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<Div> {
        let narrow = self.session.is_narrow(viewport_width);
        let panels =
            self.session
                .adaptive_panels_at(&self.settings.theme.panels, side, viewport_width);
        let mut drawn = Vec::new();
        for panel in panels {
            let width = self.session.panel_width(&self.settings.theme.panels, panel);
            let place = if narrow && panel == Panel::Chats {
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(NightPalette::surface())
            } else {
                beside(width, side)
            };
            let rendered = match panel {
                Panel::Folders => Some(self.render_folders(place, cx)),
                Panel::Chats => Some(self.render_chats(place, cx)),
                Panel::Info => self.render_overlay_drawer(place, window, cx),
                Panel::Header | Panel::Pinned | Panel::Composer | Panel::Status => None,
            };
            if let Some(el) = rendered {
                if narrow {
                    drawn.push(el);
                } else {
                    let handle = self.render_splitter(panel, side, cx);
                    let wrapped = match side {
                        Side::Left => div()
                            .h_full()
                            .flex_shrink_0()
                            .flex()
                            .child(el)
                            .child(handle),
                        Side::Right => div()
                            .h_full()
                            .flex_shrink_0()
                            .flex()
                            .child(handle)
                            .child(el),
                        Side::Top | Side::Bottom => el,
                    };
                    drawn.push(wrapped);
                }
            }
        }
        drawn
    }

    fn render_folders(&mut self, place: Div, cx: &mut Context<Self>) -> Div {
        let (above, below) = self.buttons(Panel::Folders, cx);
        let vm = self.session.chat_list_vm();
        let folders = vm.folders.into_iter().map(|f| {
            let active = f.active;
            let folder = f.folder;
            let fg = if active {
                NightPalette::folder_active()
            } else {
                NightPalette::folder()
            };
            div()
                .id(("rail-folder", folder as usize))
                .relative()
                .w_full()
                .flex_shrink_0()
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
                .child(icon(f.icon.path(), 20., fg))
                .child(
                    div()
                        .face(if active {
                            Typeface::folder().bold()
                        } else {
                            Typeface::folder()
                        })
                        .text_color(fg)
                        .child(f.label),
                )
                .when(f.unread > 0, |el| {
                    el.child(
                        unread_badge(f.unread as i32, false, !active)
                            .absolute()
                            .top(px(3.))
                            // At the icon, however wide the panel is
                            .left(relative(0.5))
                            .ml(px(6.)),
                    )
                })
        });
        place
            .bg(NightPalette::bg())
            .flex()
            .flex_col()
            .items_center()
            .px(px(5.))
            .py(px(10.))
            .gap(px(4.))
            .children(above)
            .child(
                div()
                    .id("folders")
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .children(folders),
            )
            .children(below)
    }

    fn render_chats(&mut self, place: Div, cx: &mut Context<Self>) -> Div {
        let vm = self.session.chat_list_vm();
        if let Some(topics) = vm.topics {
            if self.settings.theme.panels.topics_avatar_strip && !vm.chats.is_empty() {
                let strip = self.render_avatar_strip(&vm.chats, cx);
                let topics_col =
                    self.render_forum_topics_sidebar(div().flex_1().min_w_0().h_full(), topics, cx);
                return place.flex().child(strip).child(topics_col);
            }
            return self.render_forum_topics_sidebar(place, topics, cx);
        }

        let (left, right) = self.buttons(Panel::Chats, cx);
        let top_bar = div()
            .h(px(54.))
            .flex()
            .items_center()
            .gap(px(8.))
            .px(Size::md())
            .border_b_1()
            .border_color(NightPalette::border())
            .children(left)
            .child(search_box(&self.inputs.chat_filter).flex_1().min_w_0())
            .children(right);

        let avatars = self.settings.theme.chat.avatars;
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
                    .filter_map(|idx| chats.get(idx).map(|c| chat_row(idx, c, avatars, cx)))
                    .collect()
            }),
        )
        .track_scroll(&self.sidebar_scroll)
        .flex_1();

        place.flex().flex_col().child(top_bar).child(chat_list)
    }

    fn render_avatar_strip(
        &self,
        chats: &[ChatRowVm],
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        div()
            .id("chat-avatar-strip")
            .w(px(56.))
            .h_full()
            .flex_shrink_0()
            .border_r_1()
            .border_color(NightPalette::border())
            .overflow_y_scroll()
            .py(px(6.))
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .children(chats.iter().enumerate().map(|(idx, c)| {
                let cid = c.chat_id;
                let avatar = match &c.avatar {
                    Some(path) => div()
                        .size(px(38.))
                        .rounded_full()
                        .overflow_hidden()
                        .child(img(path.clone()).size(px(38.)).object_fit(ObjectFit::Cover)),
                    None => avatar_circle(
                        c.initials.clone(),
                        NightPalette::peer(c.avatar_seed),
                        px(38.0),
                        c.online,
                    ),
                };
                div()
                    .id(("strip-chat", idx))
                    .size(px(46.))
                    .rounded(px(10.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .when(c.selected, |d| d.bg(NightPalette::surface_selected()))
                    .hover(|s| s.bg(NightPalette::surface_hover()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch(Action::OpenChat(cid), cx);
                    }))
                    .child(avatar)
            }))
    }

    fn render_forum_topics_sidebar(
        &mut self,
        place: Div,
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
                icon_button("forum-back", Icon::Back.path(), false, cx).on_click(cx.listener(
                    |this, _, _, cx| {
                        this.dispatch(Action::CloseForumTopics, cx);
                    },
                )),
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
                            .face(Typeface::panel_title())
                            .text_color(NightPalette::text_primary())
                            .child(vm.title),
                    )
                    .child(
                        div()
                            .face(Typeface::panel_subtitle())
                            .text_color(NightPalette::text_secondary())
                            .child(vm.subtitle),
                    ),
            );

        let all_row = row("topic-all", vm.all_selected)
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
                    .text_size(Size::body())
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(NightPalette::accent_text())
                    .child(icon(Icon::Topics.path(), 18., NightPalette::accent_text())),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .face(Typeface::chat_name())
                            .text_color(name_color(vm.all_selected))
                            .child(t!("gui-all-messages")),
                    )
                    .child(
                        div()
                            .face(Typeface::chat_preview())
                            .text_color(NightPalette::text_secondary())
                            .child(t!("gui-all-messages-hint")),
                    ),
            );

        let topic_rows = vm.topics.into_iter().map(|t| {
            let tid = t.topic_id;
            let selected = t.selected;
            row(("topic-row", tid as usize), selected)
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dispatch(Action::SelectTopic(Some(tid)), cx);
                }))
                .child(
                    div()
                        .size(px(38.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(NightPalette::peer(i64::from(tid)))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_size(Size::body())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(NightPalette::on_accent())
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
                                        .face(Typeface::chat_name())
                                        .text_color(name_color(selected))
                                        .child(t.name),
                                )
                                .child(
                                    div()
                                        .flex_shrink_0()
                                        .face(Typeface::time())
                                        .text_color(time_color(selected))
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
                                        .face(Typeface::chat_preview())
                                        .text_color(meta_color(selected))
                                        .child(t.snippet),
                                )
                                .when(t.unread > 0, |row| {
                                    row.child(unread_badge(t.unread, selected, t.muted))
                                }),
                        ),
                )
        });

        place.flex().flex_col().child(header).child(
            div()
                .id("forum-topics-scroll")
                .flex_1()
                .overflow_y_scrollbar()
                .flex()
                .flex_col()
                .child(all_row)
                .children(topic_rows),
        )
    }
}

/// One row of the chat list.
fn chat_row(
    idx: usize,
    c: &ChatRowVm,
    avatars: bool,
    cx: &mut Context<TelegramApp>,
) -> gpui::Stateful<Div> {
    let cid = c.chat_id;
    let selected = c.selected;
    let avatar = avatars.then(|| match &c.avatar {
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
            NightPalette::peer(c.avatar_seed),
            px(44.0),
            c.online,
        ),
    });
    row(("chat-row", idx), selected)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| this.dispatch(Action::OpenChat(cid), cx)),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                this.open_menu(Menu::Chat { chat_id: cid }, ev.position, window, cx);
            }),
        )
        .children(avatar)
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
                                .face(Typeface::chat_name())
                                .text_color(name_color(selected))
                                .child(c.name.clone()),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(3.))
                                .flex_shrink_0()
                                .face(Typeface::time())
                                .text_color(time_color(selected))
                                .children(
                                    c.read
                                        .icon()
                                        .map(|i| icon(i.path(), 13.0, time_color(selected))),
                                )
                                .child(c.time.clone()),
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
                                            .face(Typeface::chat_preview())
                                            .text_color(NightPalette::draft())
                                            .child(t!("gui-draft")),
                                    )
                                })
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .face(Typeface::chat_preview())
                                        .text_color(if selected {
                                            NightPalette::text_primary()
                                        } else {
                                            NightPalette::text_secondary()
                                        })
                                        .child(c.snippet.clone()),
                                ),
                        )
                        .when(c.unread_mentions > 0, |row| {
                            row.child(badge("@", unread_colors(false, false)))
                        })
                        .when(c.unread > 0, |row| {
                            row.child(unread_badge(c.unread, selected, c.muted))
                        })
                        .when(c.unread == 0 && c.pinned, |row| {
                            row.child(icon(Icon::Pin.path(), 14., meta_color(selected)))
                        }),
                ),
        )
}
