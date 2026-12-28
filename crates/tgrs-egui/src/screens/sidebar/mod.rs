//! The folders rail, the chat list and a forum's topic list, drawn from the session's
//! [`ChatListVm`].

use egui::{
    Align, Align2, CentralPanel, Frame, Layout, Margin, Panel, Rect, Role, ScrollArea, Sense, Ui,
    Vec2, WidgetInfo, pos2, vec2,
};
use tgrs_app::{
    session::{
        Action, Input, Menu,
        view_model::chat_list::{ChatListVm, ChatRowVm, FolderVm, TopicListVm},
    },
    theme::panels::{self, Side},
};
use tgrs_assets::Icon;
use tgrs_egui_ui::{
    atoms::{
        avatar::{Avatar, Face, paint_avatar},
        button::{icon_button, pointing},
        tag::{paint_badge, unread_colors},
        text_box::Look,
    },
    icons::icon,
    molecules::{
        row::{ChatRow, chat_row, chat_row_height},
        title::title,
    },
    tokens::{NightPalette as P, Size, Typeface, bold},
};
use tgrs_i18n::t;

use super::{panel_at, title_lines};
use crate::app::TelegramApp;

/// Height of a folder in the rail.
const FOLDER: f32 = 50.0;

/// A panel in the sidebar's colors.
fn pane(margin: Margin) -> Frame {
    Frame::new().fill(P::surface()).inner_margin(margin)
}

impl TelegramApp {
    /// The panels beside the open chat.
    pub(crate) fn beside(&mut self, ui: &mut Ui) {
        let vm = self.session.chat_list_vm();
        for side in [Side::Left, Side::Right] {
            let shown = self.session.panels_at(&self.settings.theme.panels, side);
            for panel in shown {
                let size = self.settings.theme.panels.get(panel).size;
                let at = panel_at(side, panel.name()).exact_size(size);
                match panel {
                    panels::Panel::Folders => self.folders(ui, at, &vm),
                    panels::Panel::Chats => self.chat_list(ui, at, &vm),
                    panels::Panel::Info => self.drawer(ui, at),
                    _ => {}
                }
            }
        }
    }

    fn folders(&mut self, ui: &mut Ui, panel: Panel, vm: &ChatListVm) {
        let frame = Frame::new()
            .fill(P::bg())
            .inner_margin(Margin::symmetric(5, 10));
        let above = self.buttons_of(panels::Panel::Folders, |place| &place.left);
        let below = self.buttons_of(panels::Panel::Folders, |place| &place.right);
        panel.frame(frame).show(ui, |ui| {
            ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
                self.buttons(ui, below.iter().rev());
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    self.buttons(ui, &above);
                    ScrollArea::vertical().show(ui, |ui| {
                        for folder in &vm.folders {
                            if folder_tab(ui, folder).clicked() {
                                self.out.push(Action::SetFolder(folder.folder));
                            }
                        }
                    });
                });
            });
        });
    }

    fn chat_list(&mut self, ui: &mut Ui, panel: Panel, vm: &ChatListVm) {
        panel.frame(pane(Margin::ZERO)).show(ui, |ui| {
            if let Some(topics) = &vm.topics {
                if self.settings.theme.panels.topics_avatar_strip && !vm.chats.is_empty() {
                    Panel::left("chat-avatar-strip")
                        .exact_size(56.0)
                        .frame(
                            Frame::new()
                                .fill(P::surface())
                                .stroke(egui::Stroke::new(1.0, P::border()))
                                .inner_margin(Margin::symmetric(4, 6)),
                        )
                        .show(ui, |ui| {
                            ScrollArea::vertical()
                                .id_salt("topic-avatar-strip")
                                .show(ui, |ui| {
                                    ui.vertical_centered(|ui| {
                                        ui.spacing_mut().item_spacing.y = 4.0;
                                        for chat in &vm.chats {
                                            self.strip_avatar(ui, chat);
                                        }
                                    });
                                });
                        });
                }
                CentralPanel::default()
                    .frame(pane(Margin::ZERO))
                    .show(ui, |ui| self.topics(ui, topics));
                return;
            }
            let before = self.buttons_of(panels::Panel::Chats, |place| &place.left);
            let after = self.buttons_of(panels::Panel::Chats, |place| &place.right);
            Panel::top("chat-filter")
                .exact_size(54.0)
                .frame(pane(Margin::symmetric(12, 0)))
                .show(ui, |ui| {
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        self.buttons(ui, &before);
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            self.buttons(ui, after.iter().rev());
                            let filter = self.session.sidebar.filter.clone();
                            let hint = t!("gui-search");
                            self.text_box(ui, Input::ChatFilter, &filter, hint, Look::Search);
                        });
                    });
                });
            CentralPanel::default()
                .frame(pane(Margin::ZERO))
                .show(ui, |ui| self.chats(ui, &vm.chats));
        });
    }

    fn strip_avatar(&mut self, ui: &mut Ui, chat: &ChatRowVm) {
        if let Some(path) = &chat.avatar {
            let _ = self.picture(path);
        }
        let (rect, response) = ui.allocate_exact_size(Vec2::splat(46.0), Sense::click());
        response.widget_info(|| {
            WidgetInfo::selected(Role::Button, ui.is_enabled(), chat.selected, &chat.name)
        });
        if ui.is_rect_visible(rect) {
            if chat.selected || response.hovered() {
                let bg = if chat.selected {
                    P::surface_selected()
                } else {
                    P::surface_hover()
                };
                ui.painter().rect_filled(rect, 10.0, bg);
            }
            let avatar = Avatar {
                face: match &chat.avatar {
                    Some(path) => Face::File(path),
                    None => Face::Text(&chat.initials),
                },
                color: P::peer(chat.avatar_seed),
                online: chat.online,
            };
            let area = Rect::from_center_size(rect.center(), Vec2::splat(38.0));
            paint_avatar(ui, area, avatar);
        }
        if pointing(ui, response).clicked() {
            self.out.push(Action::OpenChat(chat.chat_id));
        }
    }

    fn chats(&mut self, ui: &mut Ui, chats: &[ChatRowVm]) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let height = chat_row_height();
        let area = ScrollArea::vertical().auto_shrink(false);
        area.show_rows(ui, height, chats.len(), |ui, range| {
            self.out.extend(self.session.chat_shown(range.end));
            for chat in &chats[range] {
                self.chat_row(ui, chat);
            }
        });
    }

    fn chat_row(&mut self, ui: &mut Ui, chat: &ChatRowVm) {
        if let Some(path) = &chat.avatar {
            // Remembered, to be forgotten with the others
            let _ = self.picture(path);
        }
        let avatar = self.settings.theme.chat.avatars.then(|| Avatar {
            face: match &chat.avatar {
                Some(path) => Face::File(path),
                None => Face::Text(&chat.initials),
            },
            color: P::peer(chat.avatar_seed),
            online: chat.online,
        });
        let row = ChatRow {
            avatar,
            title: &chat.name,
            read_icon: chat.read.icon().map(Icon::path),
            time: &chat.time,
            snippet: &chat.snippet,
            draft: chat.has_draft.then(|| t!("gui-draft")),
            mentioned: chat.unread_mentions > 0,
            unread: chat.unread,
            muted: chat.muted,
            icon: chat.pinned.then(|| Icon::Pin.path()),
            selected: chat.selected,
        };
        let response = ui.push_id(chat.chat_id, |ui| chat_row(ui, &row)).inner;
        if response.clicked() {
            self.out.push(Action::OpenChat(chat.chat_id));
        }
        if response.secondary_clicked() {
            let chat_id = chat.chat_id;
            self.open_menu(ui, Menu::Chat { chat_id });
        }
    }

    fn topics(&mut self, ui: &mut Ui, vm: &TopicListVm) {
        let height = self.settings.theme.panels.get(panels::Panel::Header).size;
        Panel::top("forum")
            .exact_size(height)
            .frame(pane(Margin::symmetric(10, 0)))
            .show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = Size::sm();
                    if icon_button(ui, Icon::Back.path(), false).clicked() {
                        self.out.push(Action::CloseForumTopics);
                    }
                    let lines = title_lines(vm.title.clone(), &*vm.subtitle, P::text_secondary());
                    title(ui, 0.0, lines);
                });
            });
        CentralPanel::default()
            .frame(pane(Margin::ZERO))
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing.y = 0.0;
                ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
                    let all = ChatRow {
                        avatar: Some(Avatar {
                            face: Face::Icon(Icon::Topics.path(), P::accent_text()),
                            color: P::surface_elevated(),
                            online: false,
                        }),
                        title: t!("gui-all-messages"),
                        snippet: t!("gui-all-messages-hint"),
                        selected: vm.all_selected,
                        ..Default::default()
                    };
                    if chat_row(ui, &all).clicked() {
                        self.out.push(Action::SelectTopic(None));
                    }
                    for topic in &vm.topics {
                        let row = ChatRow {
                            avatar: Some(Avatar {
                                face: Face::Text("#"),
                                color: P::peer(i64::from(topic.topic_id)),
                                online: false,
                            }),
                            title: &topic.name,
                            time: &topic.time,
                            snippet: &topic.snippet,
                            unread: topic.unread,
                            muted: topic.muted,
                            selected: topic.selected,
                            ..Default::default()
                        };
                        if chat_row(ui, &row).clicked() {
                            self.out.push(Action::SelectTopic(Some(topic.topic_id)));
                        }
                    }
                });
            });
    }
}

/// A folder in the rail: its icon over its name, and how many of its chats are unread.
fn folder_tab(ui: &mut Ui, folder: &FolderVm) -> egui::Response {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), FOLDER), Sense::click());
    let enabled = ui.is_enabled();
    response
        .widget_info(|| WidgetInfo::selected(Role::Button, enabled, folder.active, folder.label));
    let painter = ui.painter();
    let fg = if folder.active {
        P::folder_active()
    } else {
        P::folder()
    };
    let bg = match (folder.active, response.hovered() || response.has_focus()) {
        (_, true) => P::surface_hover(),
        (true, false) => P::surface_elevated(),
        (false, false) => P::bg(),
    };
    painter.rect_filled(rect, 10.0, bg);
    if folder.active {
        let bar = Rect::from_center_size(rect.left_center() - vec2(3.5, 0.0), vec2(3.0, 28.0));
        painter.rect_filled(bar, 2.0, fg);
    }
    let at = Rect::from_center_size(pos2(rect.center().x, rect.top() + 17.0), Vec2::splat(20.0));
    icon(folder.icon.path(), 20.0, fg).paint_at(ui, at);
    let font = if folder.active {
        bold(Typeface::folder())
    } else {
        Typeface::folder()
    };
    let label = pos2(rect.center().x, rect.bottom() - 11.0);
    painter.text(label, Align2::CENTER_CENTER, folder.label, font, fg);
    if folder.unread > 0 {
        let corner = pos2(rect.right() - 3.0, rect.top() + 3.0);
        let colors = unread_colors(false, !folder.active);
        paint_badge(
            ui,
            Align2::RIGHT_TOP,
            corner,
            &folder.unread.to_string(),
            colors,
        );
    }
    pointing(ui, response)
}
