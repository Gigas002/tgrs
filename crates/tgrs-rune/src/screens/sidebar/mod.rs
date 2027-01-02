//! The folders rail, the chat list and a forum's topic list, drawn from the session's
//! [`ChatListVm`](tgrs_app::session::view_model::chat_list::ChatListVm).

use std::{borrow::Cow, rc::Rc};

use rune::{Color, Drag, El, GrowthSpec, Image, Phase, PointerPress, ScrollSpec, Tx, col, el, row};
use tgrs_app::{
    session::{
        Action, Input, Menu,
        view_model::chat_list::{ArchiveVm, ChatRowVm, FolderVm, SignVm, TopicListVm},
    },
    theme::panels::{Panel, Side},
};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_rune_ui::{
    atoms::{
        avatar::{Avatar, Face, dot},
        button::{icon_button, pressable},
        label::{strong, text, titles},
        ripple::ripple,
        tag::{badge, unread_colors},
        text_box::Look,
    },
    icons::icon,
    molecules::row::{ChatRow, Sign, SmallPicture, chat_row, chat_row_height},
    tokens::{NightPalette as P, Size, Typeface},
};

use super::{across, beside, marks};
use crate::app::{TelegramApp, run};

/// A list that scrolls in what is left of a column.
fn list(key: &'static str) -> El {
    col()
        .key(key)
        .grow(1.0)
        .min_h(0.0)
        .scroll(ScrollSpec::default())
}

/// Where the splitter is over the panel, for no width of its own is left for it, it is as wide
/// as this for the mouse.
const EDGE: f32 = 4.0;

/// What is dragged to size a side panel, `width` wide between it and the main chat column.
fn panel_splitter(panel: Panel, side: Side, width: f32) -> El {
    el().key(format!("splitter-{}-{side:?}", panel.name()))
        .w(width)
        .h_full()
        .shrink_by(0.0)
        .fill(P::surface())
        .hover_fill(P::accent())
        .on_drag(
            move |app: &mut TelegramApp, drag: &mut Drag, _: &mut Tx| match drag.phase {
                Phase::Down => {
                    if drag.clicks >= 2 {
                        app.drag_resize = None;
                        app.dispatch(Action::ResetPanelSizes);
                    } else {
                        let start_w = app.session.panel_width(&app.settings.theme.panels, panel);
                        app.drag_resize = Some((panel, side, drag.window[0], start_w));
                    }
                }
                Phase::Move => {
                    if let Some((active_panel, active_side, start_x, start_w)) = app.drag_resize
                        && active_panel == panel
                    {
                        let delta = drag.window[0] - start_x;
                        let next_w = match active_side {
                            Side::Left => start_w + delta,
                            Side::Right => start_w - delta,
                            Side::Top | Side::Bottom => start_w,
                        };
                        app.dispatch(Action::ResizePanel {
                            panel,
                            width: next_w,
                        });
                    }
                }
                Phase::Up => {
                    app.drag_resize = None;
                }
            },
        )
}

/// A panel beside the chat.
pub(crate) struct Beside {
    pub(crate) panel: El,
    pub(crate) width: f32,
    /// A line is between it and what is next to it, where there is no space for it.
    pub(crate) lined: bool,
}

impl TelegramApp {
    /// The panels at the left or right `side` of the window, from the edge inwards.
    pub(crate) fn beside(&self, side: Side, window_width: f32) -> Vec<Beside> {
        let panels = &self.settings.theme.panels;
        let narrow = self.session.is_narrow(window_width);
        let list = self.session.adaptive_panels_at(panels, side, window_width);
        let folders_w: f32 = if narrow && list.contains(&Panel::Folders) {
            self.session.panel_width(panels, Panel::Folders)
        } else {
            0.0
        };
        let drawn = |panel: Panel| {
            let size = if narrow && panel == Panel::Chats {
                (window_width - folders_w).max(200.0)
            } else {
                self.session.panel_width(panels, panel)
            };
            // Built anew at the other side: a virtual list that moves fails a check of Rune's
            let key = format!("{} {side:?}", panel.name());
            let place = beside(size, side).key(key);
            let drawn_panel = match panel {
                Panel::Folders => self.folders(place),
                Panel::Chats => self.chat_list(place),
                Panel::Info => self.drawer(place)?,
                Panel::Header | Panel::Pinned | Panel::Composer | Panel::Status => return None,
            };
            let shown = |width, el| Beside {
                panel: el,
                width,
                // The rail has another color
                lined: panel != Panel::Folders,
            };
            if narrow {
                Some(shown(size, drawn_panel))
            } else {
                let width = Size::splitter();
                if width <= 0.0 {
                    let clear = P::surface().alpha(0.0);
                    let handle = panel_splitter(panel, side, EDGE);
                    let handle = handle.fill(clear).hover_fill(clear);
                    let handle = match side {
                        Side::Right => handle.pin(Some(0.0), Some(0.0), None, Some(0.0)),
                        _ => handle.pin(None, Some(0.0), Some(0.0), Some(0.0)),
                    };
                    let panel = row().h_full().shrink_by(0.0).child(drawn_panel);
                    return Some(shown(size, panel.child(handle)));
                }
                let handle = panel_splitter(panel, side, width);
                let combined = match side {
                    Side::Left => row()
                        .h_full()
                        .shrink_by(0.0)
                        .child(drawn_panel)
                        .child(handle),
                    Side::Right => row()
                        .h_full()
                        .shrink_by(0.0)
                        .child(handle)
                        .child(drawn_panel),
                    Side::Top | Side::Bottom => drawn_panel,
                };
                Some(shown(size + width, combined))
            }
        };
        list.into_iter().filter_map(drawn).collect()
    }

    fn folders(&self, place: El) -> El {
        let vm = self.session.chat_list_vm();
        let [above, below] = self.buttons(Panel::Folders);
        let folders = vm.folders.iter().map(folder_tab);
        let folders = col().gap(Size::folder_gap()).children(folders);
        place
            .fill(P::bg())
            .px(Size::folder_x())
            .py(10.0)
            .gap(Size::folder_list_gap())
            .items_center()
            .children(self.decorations(
                tgrs_app::theme::decorations::Target::Folders,
                tgrs_app::theme::decorations::Layer::Behind,
            ))
            .children(above)
            .child(list("folder-list").w_full().child(folders))
            .children(below)
            .children(self.decorations(
                tgrs_app::theme::decorations::Target::Folders,
                tgrs_app::theme::decorations::Layer::Above,
            ))
    }

    fn chat_list(&self, place: El) -> El {
        let vm = self.session.chat_list_vm();
        if let Some(topics) = vm.topics {
            let height = self.settings.theme.panels.get(Panel::Header).size;
            let topics_col = col()
                .grow(1.0)
                .shrink()
                .min_w(0.0)
                .h_full()
                .children(topics_pane(self, topics, height));
            if self.settings.theme.panels.topics_avatar_strip && !vm.chats.is_empty() {
                let strip = self.avatar_strip(&vm.chats);
                return place.key("topics").child(
                    row()
                        .grow(1.0)
                        .h_full()
                        .min_h(0.0)
                        .child(strip)
                        .child(topics_col),
                );
            }
            return place.key("topics").child(topics_col);
        }
        let filter = self.text_box(Input::ChatFilter, t!("gui-search"), Look::Search);
        let [before, after] = self.buttons(Panel::Chats);
        let filter = row()
            .h(54.0)
            .pl(Size::search_left())
            .pr(Size::search_right())
            .gap(Size::search_gap())
            .items_center()
            .children(before)
            .child(filter.grow(1.0).shrink())
            .children(after);
        let head = match vm.inside {
            Some(title) => {
                let title = titles(title, "", P::text_secondary());
                head(title, 54.0, Action::ToggleArchiveFolder)
            }
            None => filter,
        };
        place
            .children(self.decorations(
                tgrs_app::theme::decorations::Target::Chats,
                tgrs_app::theme::decorations::Layer::Behind,
            ))
            .child(head)
            .child(chats(vm.archive, vm.chats))
            .children(self.decorations(
                tgrs_app::theme::decorations::Target::Chats,
                tgrs_app::theme::decorations::Layer::Above,
            ))
    }

    /// Horizontal chats/contacts bar when `[panels.chats] side` is `top` or `bottom`.
    pub(crate) fn chats_bar(&self, side: Side) -> Option<El> {
        let place = self.settings.theme.panels.get(Panel::Chats);
        let topics = self.session.sidebar.forum_chat_id.is_some();
        if place.side != side || (!place.visible && !topics) {
            return None;
        }
        let vm = self.session.chat_list_vm();
        let [before, after] = self.buttons(Panel::Chats);
        let filter = self.text_box(Input::ChatFilter, t!("gui-search"), Look::Search);
        let lead = match (&vm.topics, vm.inside) {
            (Some(topics), _) => row()
                .shrink_by(0.0)
                .gap(6.0)
                .items_center()
                .child(
                    icon_button(Icon::Back.path(), false).on_press(run(Action::CloseForumTopics)),
                )
                .child(strong(
                    &topics.title,
                    Typeface::panel_title(),
                    P::text_primary(),
                )),
            (None, Some(title)) => row()
                .shrink_by(0.0)
                .gap(6.0)
                .items_center()
                .child(
                    icon_button(Icon::Back.path(), false)
                        .on_press(run(Action::ToggleArchiveFolder)),
                )
                .child(strong(title, Typeface::panel_title(), P::text_secondary())),
            (None, None) => row()
                .shrink_by(0.0)
                .gap(Size::search_gap())
                .items_center()
                .children(before)
                .child(el().w(180.0).shrink_by(0.0).child(filter))
                .children(after),
        };
        let show_avatars = self.settings.theme.chat.avatars;
        let strip_items: Vec<El> = if let Some(topics) = vm.topics {
            let mut items = Vec::with_capacity(topics.topics.len() + 1);
            items.push(
                strip_cell(
                    row()
                        .key("topic-all-h")
                        .h(44.0)
                        .px(10.0)
                        .gap(6.0)
                        .items_center()
                        .radius(Size::radius()),
                    topics.all_selected,
                )
                .label(t!("gui-all-messages"))
                .fill(if topics.all_selected {
                    P::surface_selected()
                } else {
                    P::surface_elevated()
                })
                .hover_fill(P::surface_hover())
                .child(text(
                    t!("gui-all-messages"),
                    Typeface::chat_name(),
                    P::text_primary(),
                ))
                .on_press(run(Action::SelectTopic(None))),
            );
            for topic in topics.topics {
                let tid = topic.topic_id;
                let (bg_c, fg_c) = unread_colors(topic.selected, topic.muted);
                let count = (topic.unread > 0).then(|| badge(topic.unread.to_string(), bg_c, fg_c));
                items.push(
                    strip_cell(
                        row()
                            .key(format!("topic-h-{tid}"))
                            .h(44.0)
                            .px(10.0)
                            .gap(6.0)
                            .items_center()
                            .radius(Size::radius()),
                        topic.selected,
                    )
                    .label(&topic.name)
                    .fill(if topic.selected {
                        P::surface_selected()
                    } else {
                        P::surface_elevated()
                    })
                    .hover_fill(P::surface_hover())
                    .child(text(&topic.name, Typeface::chat_name(), P::text_primary()))
                    .children(count)
                    .on_press(run(Action::SelectTopic(Some(tid)))),
                );
            }
            items
        } else {
            let mut items = Vec::with_capacity(vm.chats.len() + usize::from(vm.archive.is_some()));
            if let Some(archive) = vm.archive {
                let (bg_c, fg_c) = unread_colors(false, true);
                let count =
                    (archive.unread > 0).then(|| badge(archive.unread.to_string(), bg_c, fg_c));
                items.push(
                    strip_cell(
                        row()
                            .key("archive-h")
                            .h(48.0)
                            .px(10.0)
                            .gap(8.0)
                            .items_center()
                            .radius(Size::radius()),
                        false,
                    )
                    .label(archive.name)
                    .fill(P::surface_elevated())
                    .hover_fill(P::surface_hover())
                    .child(icon(Icon::FolderArchive.path(), 18.0, P::text_secondary()))
                    .child(text(archive.name, Typeface::chat_name(), P::text_primary()))
                    .children(count)
                    .on_press(run(Action::ToggleArchiveFolder)),
                );
            }
            for chat in &vm.chats {
                let chat_id = chat.chat_id;
                let picture = chat
                    .avatar
                    .as_deref()
                    .filter(|_| show_avatars)
                    .and_then(|path| self.picture(path, 34.0));
                let av = show_avatars.then(|| {
                    tgrs_rune_ui::atoms::avatar::avatar(
                        Avatar {
                            face: match &picture {
                                Some(p) => Face::Picture(p.pixels()),
                                None => Face::Text(&chat.initials),
                            },
                            colors: P::picture(chat.avatar_seed),
                            dot: dot(chat.online),
                        },
                        34.0,
                    )
                });
                let fg = if chat.selected {
                    P::on_accent()
                } else {
                    P::text_primary()
                };
                let bg = if chat.selected {
                    P::surface_selected()
                } else {
                    P::surface_elevated()
                };
                let (bg_c, fg_c) = unread_colors(chat.selected, chat.muted);
                let unread = (chat.unread > 0).then(|| badge(chat.unread.to_string(), bg_c, fg_c));
                items.push(
                    strip_cell(
                        row()
                            .key(format!("chat-h-{chat_id}"))
                            .h(48.0)
                            .px(10.0)
                            .gap(8.0)
                            .items_center()
                            .shrink_by(0.0)
                            .radius(Size::radius()),
                        chat.selected,
                    )
                    .label(&chat.name)
                    .fill(bg)
                    .hover_fill(if chat.selected {
                        P::surface_selected_hover()
                    } else {
                        P::surface_hover()
                    })
                    .children(av)
                    .child(text(&chat.name, Typeface::chat_name(), fg))
                    .children(unread)
                    .on_press(run(Action::OpenChat(chat_id)))
                    .on_secondary_press(
                        move |app: &mut Self, at: PointerPress, _: &mut Tx| {
                            app.open_menu(Menu::Chat { chat_id }, [at.x, at.y, 0.0, 0.0]);
                        },
                    ),
                );
            }
            items
        };

        let strip = row()
            .key("horizontal-chats-strip")
            .grow(1.0)
            .min_w(0.0)
            .h_full()
            .items_center()
            .scroll_x()
            .child(
                row()
                    .h_full()
                    .items_center()
                    .gap(8.0)
                    .px(6.0)
                    .children(strip_items),
            );

        Some(
            across(place.size, side)
                .key(format!("chats {side:?}"))
                .px(10.0)
                .gap(10.0)
                .children(self.decorations(
                    tgrs_app::theme::decorations::Target::Chats,
                    tgrs_app::theme::decorations::Layer::Behind,
                ))
                .child(lead)
                .child(strip)
                .children(self.decorations(
                    tgrs_app::theme::decorations::Target::Chats,
                    tgrs_app::theme::decorations::Layer::Above,
                )),
        )
    }

    fn avatar_strip(&self, chats: &[ChatRowVm]) -> El {
        let items = chats.iter().map(|chat| {
            let picture = chat
                .avatar
                .as_deref()
                .and_then(|path| self.picture(path, 38.0));
            let face = Avatar {
                face: match &picture {
                    Some(p) => Face::Picture(p.pixels()),
                    None => Face::Text(&chat.initials),
                },
                colors: P::picture(chat.avatar_seed),
                dot: dot(chat.online),
            };
            let bg = if chat.selected {
                P::surface_selected()
            } else {
                P::surface()
            };
            let tile = pressable(el().size(48.0, 48.0).center().radius(10.0))
                .key(format!("strip-{}", chat.chat_id))
                .label(&chat.name)
                .fill(bg)
                .hover_fill(P::surface_hover());
            ripple(tile, chat_wave(chat.selected), 10.0)
                .child(tgrs_rune_ui::atoms::avatar::avatar(face, 38.0))
                .on_press(run(Action::OpenChat(chat.chat_id)))
        });
        row()
            .h_full()
            .shrink_by(0.0)
            .child(
                col()
                    .w(56.0)
                    .h_full()
                    .shrink_by(0.0)
                    .py(6.0)
                    .gap(4.0)
                    .items_center()
                    .child(
                        list("chat-avatar-strip")
                            .w_full()
                            .child(col().gap(4.0).items_center().children(items)),
                    ),
            )
            .child(el().w(1.0).h_full().fill(P::border()))
    }

    fn chat_row(&self, chat: &ChatRowVm) -> El {
        let show = self.settings.theme.chat.avatars;
        let picture = chat.avatar.as_deref().filter(|_| show);
        let picture = picture.and_then(|path| self.picture(path, Size::chat_avatar()));
        let avatar = show.then(|| Avatar {
            face: match &picture {
                Some(picture) => Face::Picture(picture.pixels()),
                None => Face::Text(&chat.initials),
            },
            colors: P::picture(chat.avatar_seed),
            dot: dot(chat.online),
        });
        let chat_id = chat.chat_id;
        let small = self.sign_pictures(chat.sign.as_ref());
        chat_row(&ChatRow {
            avatar,
            title: &chat.name,
            kind: chat.kind.map(Icon::path),
            marks: marks(chat.read),
            time: &chat.time,
            author: &chat.author,
            sign: sign(chat.sign.as_ref(), &small),
            lead: &chat.lead,
            snippet: &chat.snippet,
            bright: &[],
            draft: chat.has_draft.then(|| t!("gui-draft")),
            mentioned: chat.unread_mentions > 0,
            unread: chat.unread,
            muted: chat.muted,
            icon: chat.pinned.then(|| Icon::Pin.path()),
            selected: chat.selected,
        })
        .on_press(run(Action::OpenChat(chat_id)))
        .on_secondary_press(move |app: &mut Self, at: PointerPress, _: &mut Tx| {
            app.open_menu(Menu::Chat { chat_id }, [at.x, at.y, 0.0, 0.0]);
        })
    }
}

/// What stands for the media of a last message, with the pictures it has.
fn sign<'a>(of: Option<&SignVm>, small: &'a [Option<Image>]) -> Option<Sign<'a>> {
    Some(match of? {
        SignVm::Icon(icon) => Sign::Icon(icon.path()),
        SignVm::Pictures(pictures) => {
            let pictures = pictures.iter().zip(small).filter_map(|(it, small)| {
                Some(SmallPicture {
                    pixels: small.as_ref()?.pixels(),
                    is_round: it.is_round,
                    play: it.is_video.then(|| Icon::Play.path()),
                })
            });
            let pictures: Vec<_> = pictures.collect();
            Sign::Pictures(Some(pictures).filter(|all| !all.is_empty())?)
        }
    })
}

/// The archive as a row over the chats.
fn archive_row(archive: &ArchiveVm) -> El {
    let row = chat_row(&ChatRow {
        avatar: Some(Avatar {
            face: Face::Icon(Icon::FolderArchive.path(), P::on_accent()),
            colors: [P::archive(); 2],
            dot: None,
        }),
        title: archive.name,
        snippet: &archive.chats,
        bright: &archive.unread_names,
        unread: i32::try_from(archive.unread).unwrap_or(i32::MAX),
        muted: true,
        ..ChatRow::default()
    });
    row.on_press(run(Action::ToggleArchiveFolder))
}

/// The chat list, of which only what is in view is built; the archive over it.
fn chats(archive: Option<ArchiveVm>, chats: Vec<ChatRowVm>) -> El {
    let over = usize::from(archive.is_some());
    let chats: Rc<[ChatRowVm]> = chats.into();
    let keys = Rc::clone(&chats);
    let rows = col()
        .growth(GrowthSpec::default())
        .virtual_rows(
            chats.len() + over,
            chat_row_height(),
            move |_: &TelegramApp, i| match i.checked_sub(over) {
                Some(i) => Cow::Owned(keys[i].chat_id.to_string()),
                None => Cow::Borrowed("archive"),
            },
            move |app: &TelegramApp, i| match (i.checked_sub(over), &archive) {
                (None, Some(archive)) => archive_row(archive),
                (i, _) => app.chat_row(&chats[i.unwrap_or_default()]),
            },
        )
        .on_visible_rows(move |app: &mut TelegramApp, rows| {
            let rows = rows.start.saturating_sub(over)..rows.end.saturating_sub(over);
            app.dispatch_later(app.session.chats_shown(rows));
            false
        });
    list("chats").child(rows)
}

/// `place`, a chat or a topic of a bar, as something that can be pressed.
fn strip_cell(place: El, selected: bool) -> El {
    ripple(pressable(place), chat_wave(selected), Size::radius())
}

/// What a press makes in a chat.
fn chat_wave(selected: bool) -> Color {
    if selected {
        P::active_ripple()
    } else {
        P::chat_ripple()
    }
}

/// Over a list that is shown instead of the chats: its `title`, after the button that does
/// `leave`.
fn head(title: El, height: f32, leave: Action) -> El {
    let back = icon_button(Icon::Back.path(), false);
    row()
        .h(height)
        .px(10.0)
        .gap(Size::sm())
        .items_center()
        .child(back.on_press(run(leave)))
        .child(title)
}

impl TelegramApp {
    /// The pictures of `sign`, if it has some.
    fn sign_pictures(&self, sign: Option<&SignVm>) -> Vec<Option<Image>> {
        match sign {
            Some(SignVm::Pictures(pictures)) => {
                let pictures = pictures.iter();
                pictures.map(|it| self.minithumbnail(&it.base64)).collect()
            }
            _ => Vec::new(),
        }
    }
}

fn topics_pane(app: &TelegramApp, vm: TopicListVm, height: f32) -> [El; 2] {
    let title = titles(vm.title, vm.subtitle, P::text_secondary());
    let head = head(title, height, Action::CloseForumTopics);
    let all = chat_row(&ChatRow {
        avatar: Some(Avatar {
            face: Face::Icon(Icon::Topics.path(), P::accent_text()),
            colors: [P::surface_elevated(); 2],
            dot: None,
        }),
        title: t!("gui-all-messages"),
        snippet: t!("gui-all-messages-hint"),
        selected: vm.all_selected,
        ..ChatRow::default()
    });
    let topics = vm.topics.iter().map(|topic| {
        let small = app.sign_pictures(topic.sign.as_ref());
        let shown = chat_row(&ChatRow {
            avatar: Some(Avatar {
                face: Face::Text("#"),
                colors: P::picture(i64::from(topic.topic_id)),
                dot: None,
            }),
            title: &topic.name,
            time: &topic.time,
            author: &topic.author,
            sign: sign(topic.sign.as_ref(), &small),
            lead: &topic.lead,
            snippet: &topic.snippet,
            unread: topic.unread,
            muted: topic.muted,
            selected: topic.selected,
            ..ChatRow::default()
        });
        shown
            .key(topic.topic_id.to_string())
            .on_press(run(Action::SelectTopic(Some(topic.topic_id))))
    });
    let rows = col()
        .child(all.key("all").on_press(run(Action::SelectTopic(None))))
        .children(topics);
    [head, list("topic-list").child(rows)]
}

/// A folder in the rail: its icon over its name, and how many of its chats are unread.
fn folder_tab(folder: &FolderVm) -> El {
    let (fg, bg) = if folder.active {
        (P::folder_active(), P::folder_active_bg())
    } else {
        (P::folder(), P::bg())
    };
    let behind = P::folder_hover();
    let hover = if behind.a > 0.0 { behind } else { bg };
    let glyph = if folder.active {
        P::folder_active_icon()
    } else {
        fg
    };
    let glyph = icon(folder.icon.path(), Size::folder_icon(), glyph);
    let label = if folder.active {
        strong(folder.label, Typeface::folder(), fg)
    } else {
        text(folder.label, Typeface::folder(), fg)
    };
    let tab = pressable(col().w_full().h(Size::folder_height()).center())
        .key(folder.label.to_string())
        .label(folder.label)
        .a11y_selected(folder.active)
        .radius(Size::folder_radius())
        .fill(bg)
        .hover_fill(hover);
    let mut tab = ripple(tab, P::folder_ripple(), Size::folder_radius())
        .child(el().h(Size::folder_icon_height()).center().child(glyph))
        .child(label.truncate().mt(Size::folder_text_gap()));
    let bar = Size::folder_bar();
    if folder.active && bar > 0.0 {
        let height = 28.0;
        let top = (Size::folder_height() - height) / 2.0;
        let bar = el().w(bar).h(height).radius(2.0).fill(P::accent_text());
        tab = tab.child(bar.pin(Some(-Size::folder_x()), Some(top), None, None));
    }
    if folder.unread > 0 {
        let count = folder_count(folder, bg);
        let place = [Size::folder_badge_top(), Size::folder_badge_right()];
        tab = tab.child(count.pin(None, Some(place[0]), Some(place[1]), None));
    }
    tab.on_press(run(Action::SetFolder(folder.folder)))
}

/// How many chats of `folder` are unread, on its tab filled with `bg`.
fn folder_count(folder: &FolderVm, bg: Color) -> El {
    let fill = match (folder.active, folder.muted) {
        (true, _) => P::folder_badge_active(),
        (false, true) => P::folder_badge_muted(),
        (false, false) => P::folder_badge(),
    };
    let mut count = badge(folder.unread.to_string(), fill, P::on_accent());
    let height = Size::folder_badge_height();
    if height > 0.0 {
        count = count.h(height).min_w(height).py(0.0);
        count = count.px(Size::folder_badge_x()).radius(height / 2.0);
    }
    let ring = Size::folder_badge_ring();
    if ring > 0.0 {
        count = count.outline(ring, 0.0, bg);
    }
    row()
        .min_w(Size::folder_badge_room())
        .child(count.key("folder-count"))
}

#[cfg(test)]
mod tests;
