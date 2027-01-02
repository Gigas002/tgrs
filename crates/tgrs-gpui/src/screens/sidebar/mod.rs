//! The folders rail, the chat list and a forum's topic list, drawn from the session's
//! [`ChatListVm`](tgrs_app::session::view_model::chat_list::ChatListVm).

use std::rc::Rc;

use gpui::{
    Context, Div, MouseButton, MouseDownEvent, Pixels, Rgba, Stateful, Window, div, prelude::*, px,
    uniform_list,
};
use gpui_component::scroll::ScrollableElement;
use tgrs_app::{
    session::{
        Action, Menu,
        view_model::chat_list::{ArchiveVm, ChatRowVm, FolderVm, SignVm, TopicListVm},
    },
    theme::panels::{Panel, Side},
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{
        avatar::{Avatar, Face, avatar, dot},
        button::{icon, icon_button},
        label::titles,
        ripple::ripple,
        tag::{badge, unread_colors},
        text_box::search_box,
    },
    molecules::row::{ChatRow, Sign, SmallPicture, chat_row},
    tokens::{Lettered, NightPalette, Size, Typeface},
};
use tgrs_i18n::t;

use super::{beside, marks};
use crate::app::TelegramApp;

/// Where the splitter is over the panel, for no width of its own is left for it, it is as wide
/// as this for the mouse.
const EDGE: Pixels = px(4.0);

/// A panel beside the chat.
pub(crate) struct Beside {
    pub(crate) panel: Div,
    pub(crate) width: Pixels,
    /// A line is between it and what is next to it, where there is no space for it.
    lined: bool,
}

impl TelegramApp {
    /// What is dragged to size a side panel, `width` wide between it and the main chat column.
    fn render_splitter(
        &self,
        panel: Panel,
        side: Side,
        width: Pixels,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        div()
            .id(("splitter", panel as usize * 8 + side as usize))
            .w(width)
            .flex_shrink_0()
            .h_full()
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
    ) -> Vec<Beside> {
        let narrow = self.session.is_narrow(viewport_width);
        let panels =
            self.session
                .adaptive_panels_at(&self.settings.theme.panels, side, viewport_width);
        let [left, right] = self.corners;
        let mut drawn = Vec::new();
        for panel in panels {
            let width = self.session.panel_width(&self.settings.theme.panels, panel);
            let place = if narrow && panel == Panel::Chats {
                div()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .bg(NightPalette::surface())
                    .rounded_br(right)
            } else {
                beside(width, side)
            };
            // The first is at the edge of the window
            let place = match side {
                Side::Left if drawn.is_empty() => place.rounded_bl(left),
                Side::Right if drawn.is_empty() => place.rounded_br(right),
                _ => place,
            };
            let scale = window.scale_factor();
            let rendered = match panel {
                Panel::Folders => Some(self.render_folders(place, scale, cx)),
                Panel::Chats => Some(self.render_chats(place, scale, cx)),
                Panel::Info => self.render_overlay_drawer(place, window, cx),
                Panel::Header | Panel::Pinned | Panel::Composer | Panel::Status => None,
            };
            let Some(rendered) = rendered else {
                continue;
            };
            let splitter = Size::splitter();
            let panel_of = |panel_drawn| Beside {
                panel: panel_drawn,
                width: px(width) + splitter,
                // The rail has another color
                lined: panel != Panel::Folders,
            };
            if narrow {
                drawn.push(panel_of(rendered));
                continue;
            }
            let row = div().h_full().flex_shrink_0().flex();
            let whole = if splitter > px(0.0) {
                let handle = self.render_splitter(panel, side, splitter, cx);
                let handle = handle
                    .bg(NightPalette::surface())
                    .hover(|s| s.bg(NightPalette::accent()));
                match side {
                    Side::Left => row.child(rendered).child(handle),
                    Side::Right => row.child(handle).child(rendered),
                    Side::Top | Side::Bottom => rendered,
                }
            } else {
                let handle = self.render_splitter(panel, side, EDGE, cx);
                let handle = handle.absolute().top_0().bottom_0();
                let handle = match side {
                    Side::Right => handle.left_0(),
                    _ => handle.right_0(),
                };
                row.relative().child(rendered).child(handle)
            };
            drawn.push(panel_of(whole));
        }
        drawn
    }

    /// The lines between the panels at `side` and what is next to them, over that, where the
    /// theme has no space between them.
    pub(crate) fn lines_beside(&self, side: Side, width: f32, panels: &[Beside]) -> Vec<Div> {
        if Size::splitter() > px(0.0) || self.session.is_narrow(width) {
            return Vec::new();
        }
        let ends = panels.iter().scan(px(0.0), |end, beside| {
            *end += beside.width;
            Some((*end, beside.lined))
        });
        let line = |end| {
            let line = div().absolute().top_0().bottom_0().w(px(1.0));
            let line = line.bg(NightPalette::border());
            match side {
                Side::Right => line.right(end),
                _ => line.left(end),
            }
        };
        ends.filter(|(_, lined)| *lined)
            .map(|(end, _)| line(end))
            .collect()
    }

    fn render_folders(&mut self, place: Div, scale: f32, cx: &mut Context<Self>) -> Div {
        let (above, below) = self.buttons(Panel::Folders, cx);
        let vm = self.session.chat_list_vm();
        let folders = vm.folders.into_iter().map(|f| {
            let folder = f.folder;
            folder_tab(&f).on_click(cx.listener(move |this, _, _, cx| {
                this.dispatch(Action::SetFolder(folder), cx);
            }))
        });
        let list = div()
            .id("folders")
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap(Size::folder_gap())
            .children(folders);
        place
            .relative()
            .bg(NightPalette::bg())
            .flex()
            .flex_col()
            .items_center()
            .px(Size::folder_x())
            .py(px(10.0))
            .gap(Size::folder_list_gap())
            .children(self.render_decorations(
                tgrs_app::theme::decorations::Target::Folders,
                tgrs_app::theme::decorations::Layer::Behind,
                scale,
            ))
            .children(above)
            .child(list)
            .children(below)
            .children(self.render_decorations(
                tgrs_app::theme::decorations::Target::Folders,
                tgrs_app::theme::decorations::Layer::Above,
                scale,
            ))
    }

    fn render_chats(&mut self, place: Div, scale: f32, cx: &mut Context<Self>) -> Div {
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

        let head = match vm.inside {
            Some(title) => {
                let title = titles(title, "", NightPalette::text_secondary());
                head(title, px(54.0), Action::ToggleArchiveFolder, cx)
            }
            None => {
                let (left, right) = self.buttons(Panel::Chats, cx);
                let filter = search_box(&self.inputs.chat_filter);
                div()
                    .h(px(54.0))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .gap(Size::search_gap())
                    .pl(Size::search_left())
                    .pr(Size::search_right())
                    .children(left)
                    .child(filter.flex_1().min_w_0())
                    .children(right)
            }
        };

        let over = usize::from(vm.archive.is_some());
        let archive = vm.archive;
        let avatars = self.settings.theme.chat.avatars;
        let chats: Rc<Vec<ChatRowVm>> = Rc::new(vm.chats);
        let chat_list = uniform_list(
            "sidebar-chats",
            chats.len() + over,
            cx.processor(move |this, range: std::ops::Range<usize>, _window, cx| {
                // GPUI draws the first row alone to measure it
                let rows = range.start.saturating_sub(over)..range.end.saturating_sub(over);
                let shown = range.len() > 1 || chats.len() + over == 1;
                let shown = shown.then(|| this.session.chats_shown(rows));
                for action in shown.into_iter().flatten() {
                    let entity = cx.entity();
                    cx.defer(move |cx| entity.update(cx, |this, cx| this.dispatch(action, cx)));
                }
                let draw = |at: usize| match (at.checked_sub(over), &archive) {
                    (None, Some(archive)) => Some(archive_row(archive, cx)),
                    (at, _) => {
                        let at = at.unwrap_or_default();
                        let chat = chats.get(at)?;
                        let sign = this.sign(chat.sign.as_ref());
                        Some(chat_of_list(at, chat, sign, avatars, cx))
                    }
                };
                range.filter_map(draw).collect()
            }),
        )
        .track_scroll(&self.sidebar_scroll)
        .flex_1();

        place
            .relative()
            .flex()
            .flex_col()
            .children(self.render_decorations(
                tgrs_app::theme::decorations::Target::Chats,
                tgrs_app::theme::decorations::Layer::Behind,
                scale,
            ))
            .child(head)
            .child(chat_list)
            .children(self.render_decorations(
                tgrs_app::theme::decorations::Target::Chats,
                tgrs_app::theme::decorations::Layer::Above,
                scale,
            ))
    }

    /// Horizontal chats/contacts bar when `[panels.chats] side` is `top` or `bottom`.
    pub(crate) fn render_chats_bar(
        &mut self,
        side: Side,
        scale: f32,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let place = self.settings.theme.panels.get(Panel::Chats).clone();
        let topics = self.session.sidebar.forum_chat_id.is_some();
        if place.side != side || (!place.visible && !topics) {
            return None;
        }
        let vm = self.session.chat_list_vm();
        let (left_btns, right_btns) = self.buttons(Panel::Chats, cx);
        let lead = match (&vm.topics, vm.inside) {
            (Some(topics), _) => div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    icon_button("h-forum-back", Icon::Back.path(), false, cx).on_click(
                        cx.listener(|this, _, _, cx| this.dispatch(Action::CloseForumTopics, cx)),
                    ),
                )
                .child(titles(
                    topics.title.clone(),
                    "",
                    NightPalette::text_primary(),
                )),
            (None, Some(title)) => div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(
                    icon_button("h-archive-back", Icon::Back.path(), false, cx).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.dispatch(Action::ToggleArchiveFolder, cx);
                        }),
                    ),
                )
                .child(titles(title, "", NightPalette::text_secondary())),
            (None, None) => div()
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(Size::search_gap())
                .children(left_btns)
                .child(
                    div()
                        .w(px(180.0))
                        .child(search_box(&self.inputs.chat_filter)),
                )
                .children(right_btns),
        };
        let avatars = self.settings.theme.chat.avatars;
        let pills: Vec<Stateful<Div>> = vm
            .chats
            .iter()
            .enumerate()
            .map(|(idx, chat)| {
                let cid = chat.chat_id;
                let bg = if chat.selected {
                    NightPalette::surface_selected()
                } else {
                    NightPalette::surface_elevated()
                };
                let fg = if chat.selected {
                    NightPalette::on_accent()
                } else {
                    NightPalette::text_primary()
                };
                let av = avatars.then(|| {
                    avatar(
                        Avatar {
                            face: Face::of(chat.avatar.clone(), chat.initials.clone()),
                            colors: NightPalette::picture(chat.avatar_seed),
                            dot: dot(chat.online),
                        },
                        34.0,
                    )
                });
                let unread = (chat.unread > 0).then(|| {
                    badge(
                        chat.unread.to_string(),
                        unread_colors(chat.selected, chat.muted),
                    )
                });
                div()
                    .id(("h-chat", idx))
                    .flex_shrink_0()
                    .h(px(48.0))
                    .px(px(10.0))
                    .gap(px(8.0))
                    .rounded(Size::radius())
                    .bg(bg)
                    .hover(|s| s.bg(NightPalette::surface_hover()))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .children(ripple(chat_wave(chat.selected), Size::radius()))
                    .children(av)
                    .child(
                        div()
                            .text_color(fg)
                            .text_size(Typeface::chat_name().size)
                            .child(chat.name.clone()),
                    )
                    .children(unread)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch(Action::OpenChat(cid), cx);
                    }))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                            this.open_menu(Menu::Chat { chat_id: cid }, ev.position, window, cx);
                        }),
                    )
            })
            .collect();

        let mut bar = div()
            .relative()
            .w_full()
            .h(px(place.size))
            .flex_shrink_0()
            .bg(NightPalette::surface())
            .px(px(10.0))
            .gap(px(10.0))
            .flex()
            .items_center();
        bar = match side {
            Side::Top => bar.border_b_1().border_color(NightPalette::border()),
            _ => bar.border_t_1().border_color(NightPalette::border()),
        };
        Some(
            bar.children(self.render_decorations(
                tgrs_app::theme::decorations::Target::Chats,
                tgrs_app::theme::decorations::Layer::Behind,
                scale,
            ))
            .child(lead)
            .child(
                div()
                    .id("horizontal-chats-strip")
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .overflow_x_scroll()
                    .flex()
                    .items_center()
                    .gap(px(8.0))
                    .children(pills),
            )
            .children(self.render_decorations(
                tgrs_app::theme::decorations::Target::Chats,
                tgrs_app::theme::decorations::Layer::Above,
                scale,
            )),
        )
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
                let radius = px(10.0);
                let face = Avatar {
                    face: Face::of(c.avatar.clone(), c.initials.clone()),
                    colors: NightPalette::picture(c.avatar_seed),
                    dot: dot(c.online),
                };
                div()
                    .id(("strip-chat", idx))
                    .size(px(46.))
                    .rounded(radius)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .when(c.selected, |d| d.bg(NightPalette::surface_selected()))
                    .hover(|s| s.bg(NightPalette::surface_hover()))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch(Action::OpenChat(cid), cx);
                    }))
                    .children(ripple(chat_wave(c.selected), radius))
                    .child(avatar(face, 38.0))
            }))
    }

    /// What stands for the media of a last message.
    fn sign(&mut self, of: Option<&SignVm>) -> Option<Sign> {
        Some(match of? {
            SignVm::Icon(icon) => Sign::Icon(icon.path()),
            SignVm::Pictures(pictures) => {
                let pictures = pictures.iter().filter_map(|it| {
                    Some(SmallPicture {
                        image: self.minithumbnail(&it.base64)?,
                        is_round: it.is_round,
                        play: it.is_video.then(|| Icon::Play.path()),
                    })
                });
                let pictures: Vec<_> = pictures.collect();
                Sign::Pictures(Some(pictures).filter(|all| !all.is_empty())?)
            }
        })
    }

    fn render_forum_topics_sidebar(
        &mut self,
        place: Div,
        vm: TopicListVm,
        cx: &mut Context<Self>,
    ) -> Div {
        let height = px(self.settings.theme.panels.get(Panel::Header).size);
        let title = titles(vm.title, vm.subtitle, NightPalette::text_secondary());
        let head = head(title, height, Action::CloseForumTopics, cx);
        let all = ChatRow {
            avatar: Some(Avatar {
                face: Face::Icon(Icon::Topics.path(), NightPalette::accent_text()),
                colors: [NightPalette::surface_elevated(); 2],
                dot: None,
            }),
            title: t!("gui-all-messages").into(),
            snippet: t!("gui-all-messages-hint").into(),
            selected: vm.all_selected,
            ..ChatRow::default()
        };
        let all = chat_row("topic-all", all)
            .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::SelectTopic(None), cx)));

        let topics = vm.topics.into_iter().map(|topic| {
            let tid = topic.topic_id;
            let row = ChatRow {
                avatar: Some(Avatar {
                    face: Face::Text("#".into()),
                    colors: NightPalette::picture(i64::from(tid)),
                    dot: None,
                }),
                title: topic.name.into(),
                time: topic.time.into(),
                author: topic.author.into(),
                sign: self.sign(topic.sign.as_ref()),
                lead: topic.lead.into(),
                snippet: topic.snippet.into(),
                unread: topic.unread,
                muted: topic.muted,
                selected: topic.selected,
                ..ChatRow::default()
            };
            chat_row(("topic-row", tid as usize), row).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.dispatch(Action::SelectTopic(Some(tid)), cx);
                },
            ))
        });

        place.flex().flex_col().child(head).child(
            div()
                .id("forum-topics-scroll")
                .flex_1()
                .overflow_y_scrollbar()
                .flex()
                .flex_col()
                .child(all)
                .children(topics),
        )
    }
}

/// The color of the wave a press makes in a chat.
fn chat_wave(selected: bool) -> Rgba {
    if selected {
        NightPalette::active_ripple()
    } else {
        NightPalette::chat_ripple()
    }
}

/// Over a list that is shown instead of the chats: its `title`, after the button that does
/// `leave`.
fn head(title: Div, height: Pixels, leave: Action, cx: &mut Context<TelegramApp>) -> Div {
    let back = icon_button("list-back", Icon::Back.path(), false, cx);
    let back = back.on_click(cx.listener(move |this, _, _, cx| this.dispatch(leave.clone(), cx)));
    div()
        .h(height)
        .flex_shrink_0()
        .px(px(10.0))
        .gap(Size::sm())
        .flex()
        .items_center()
        .child(back)
        .child(title)
}

/// The archive as a row over the chats.
fn archive_row(archive: &ArchiveVm, cx: &mut Context<TelegramApp>) -> Stateful<Div> {
    let row = ChatRow {
        avatar: Some(Avatar {
            face: Face::Icon(Icon::FolderArchive.path(), NightPalette::on_accent()),
            colors: [NightPalette::archive(); 2],
            dot: None,
        }),
        title: archive.name.into(),
        snippet: archive.chats.clone().into(),
        bright: archive.unread_names.clone(),
        unread: i32::try_from(archive.unread).unwrap_or(i32::MAX),
        muted: true,
        ..ChatRow::default()
    };
    chat_row("archive-row", row)
        .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::ToggleArchiveFolder, cx)))
}

/// One row of the chat list.
fn chat_of_list(
    at: usize,
    chat: &ChatRowVm,
    sign: Option<Sign>,
    avatars: bool,
    cx: &mut Context<TelegramApp>,
) -> Stateful<Div> {
    let chat_id = chat.chat_id;
    let row = ChatRow {
        avatar: avatars.then(|| Avatar {
            face: Face::of(chat.avatar.clone(), chat.initials.clone()),
            colors: NightPalette::picture(chat.avatar_seed),
            dot: dot(chat.online),
        }),
        title: chat.name.clone().into(),
        kind: chat.kind.map(Icon::path),
        marks: marks(chat.read),
        time: chat.time.clone().into(),
        author: chat.author.clone().into(),
        sign,
        lead: chat.lead.clone().into(),
        snippet: chat.snippet.clone().into(),
        bright: Vec::new(),
        draft: chat.has_draft.then(|| t!("gui-draft").into()),
        mentioned: chat.unread_mentions > 0,
        unread: chat.unread,
        muted: chat.muted,
        icon: chat.pinned.then(|| Icon::Pin.path()),
        selected: chat.selected,
    };
    chat_row(("chat-row", at), row)
        .on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, _, _, cx| this.dispatch(Action::OpenChat(chat_id), cx)),
        )
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                this.open_menu(Menu::Chat { chat_id }, ev.position, window, cx);
            }),
        )
}

/// A folder in the rail: its icon over its name, and how many of its chats are unread.
fn folder_tab(folder: &FolderVm) -> Stateful<Div> {
    let (fg, bg) = if folder.active {
        (
            NightPalette::folder_active(),
            NightPalette::folder_active_bg(),
        )
    } else {
        (NightPalette::folder(), NightPalette::bg())
    };
    let behind = NightPalette::folder_hover();
    let hover = if behind.a > 0.0 { behind } else { bg };
    let glyph = if folder.active {
        NightPalette::folder_active_icon()
    } else {
        fg
    };
    let glyph = icon(folder.icon.path(), Size::folder_icon().into(), glyph);
    let glyph = div()
        .h(Size::folder_icon_height())
        .flex()
        .items_center()
        .child(glyph);
    let face = Typeface::folder();
    let label = div()
        .mt(Size::folder_text_gap())
        .max_w_full()
        .truncate()
        .face(if folder.active { face.bold() } else { face })
        .text_color(fg)
        .child(folder.label);
    let bar = Size::folder_bar();
    let bar = (folder.active && bar > px(0.0)).then(|| {
        let height = px(28.0);
        div()
            .absolute()
            .left(-Size::folder_x())
            .top((Size::folder_height() - height) / 2.0)
            .w(bar)
            .h(height)
            .rounded(px(2.0))
            .bg(NightPalette::accent_text())
    });
    let count = (folder.unread > 0).then(|| {
        let count = folder_count(folder, bg);
        let count = count.absolute().top(Size::folder_badge_top());
        count.right(Size::folder_badge_right())
    });
    div()
        .id(("rail-folder", folder.folder as usize))
        .relative()
        .w_full()
        .h(Size::folder_height())
        .flex_shrink_0()
        .rounded(Size::folder_radius())
        .bg(bg)
        .hover(move |tab| tab.bg(hover))
        .cursor_pointer()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .children(ripple(NightPalette::folder_ripple(), Size::folder_radius()))
        .child(glyph)
        .child(label)
        .children(bar)
        .children(count)
}

/// How many chats of `folder` are unread, on its tab filled with `bg`.
fn folder_count(folder: &FolderVm, bg: Rgba) -> Div {
    let fill = match (folder.active, folder.muted) {
        (true, _) => NightPalette::folder_badge_active(),
        (false, true) => NightPalette::folder_badge_muted(),
        (false, false) => NightPalette::folder_badge(),
    };
    let mut count = badge(folder.unread.to_string(), (fill, NightPalette::on_accent()));
    let height = Size::folder_badge_height();
    let ring = Size::folder_badge_ring();
    if height > px(0.0) {
        count = count
            .h(height + ring * 2.0)
            .min_w(height + ring * 2.0)
            .items_center()
            .py(px(0.0))
            .px(Size::folder_badge_x())
            .rounded_full();
    }
    if ring > px(0.0) {
        count = count.border(ring).border_color(bg).m(-ring);
    }
    div().flex().min_w(Size::folder_badge_room()).child(count)
}
