//! The folders rail, the chat list and a forum's topic list, drawn from the session's
//! [`ChatListVm`](tgrs_app::session::view_model::chat_list::ChatListVm).

use egui::{
    Align, Align2, CentralPanel, CornerRadius, Frame, Layout, Margin, Panel, Rect, Role,
    ScrollArea, Sense, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use tgrs_app::{
    session::{
        Action, Input, Menu, Open,
        view_model::chat_list::{ChatRowVm, FolderVm, TopicListVm},
    },
    theme::panels::Panel as Place,
};
use tgrs_assets::Icon;
use tgrs_egui_ui::{
    atoms::{
        avatar::{Avatar, Face},
        button::{icon_button, pointing},
        label::{line, styled},
        text_box::Look,
    },
    icons::icon,
    molecules::row::{ChatRow, chat_row},
    tokens::{NightPalette as P, Size, Typeface, bold},
};
use tgrs_i18n::t;

use crate::app::TelegramApp;

/// Width of the folders rail.
const RAIL: f32 = 68.0;
/// Height of a folder in the rail.
const FOLDER: f32 = 50.0;

/// A panel in the sidebar's colors.
fn pane(margin: Margin) -> Frame {
    Frame::new().fill(P::surface()).inner_margin(margin)
}

impl TelegramApp {
    pub(crate) fn sidebar(&mut self, ui: &mut Ui) {
        let vm = self.session.chat_list_vm();
        let width = self.settings.theme.panels.get(Place::Chats).size;
        if let Some(topics) = vm.topics {
            Panel::left("sidebar")
                .exact_size(width)
                .resizable(false)
                .frame(pane(Margin::ZERO))
                .show(ui, |ui| self.topics(ui, topics));
            return;
        }

        Panel::left("folders")
            .exact_size(RAIL)
            .resizable(false)
            .frame(
                Frame::new()
                    .fill(P::bg())
                    .inner_margin(Margin::symmetric(5, 10)),
            )
            .show(ui, |ui| {
                ui.with_layout(Layout::top_down(Align::Center), |ui| {
                    if icon_button(ui, Icon::Menu.path(), vm.menu_open).clicked() {
                        self.out.push(Action::Open(Open::MainMenu));
                    }
                    ScrollArea::vertical().show(ui, |ui| {
                        for folder in &vm.folders {
                            if folder_tab(ui, folder).clicked() {
                                self.out.push(Action::SetFolder(folder.folder));
                            }
                        }
                    });
                });
            });

        Panel::left("sidebar")
            .exact_size(width)
            .resizable(false)
            .frame(pane(Margin::ZERO))
            .show(ui, |ui| {
                Panel::top("chat-filter")
                    .exact_size(54.0)
                    .frame(pane(Margin::symmetric(12, 0)))
                    .show(ui, |ui| {
                        ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                            let filter = self.session.sidebar.filter.clone();
                            let hint = t!("gui-search");
                            self.text_box(ui, Input::ChatFilter, &filter, hint, Look::Search);
                        });
                    });
                CentralPanel::default()
                    .frame(pane(Margin::ZERO))
                    .show(ui, |ui| self.chats(ui, &vm.chats));
            });
    }

    fn chats(&mut self, ui: &mut Ui, chats: &[ChatRowVm]) {
        ui.spacing_mut().item_spacing.y = 0.0;
        let height = 46.0 + Size::sm() * 2.0;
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
        let time = format!("{}{}", chat.read.prefix(), chat.time);
        let row = ChatRow {
            avatar,
            title: &chat.name,
            time: &time,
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

    fn topics(&mut self, ui: &mut Ui, vm: TopicListVm) {
        Panel::top("forum")
            .exact_size(56.0)
            .frame(pane(Margin::symmetric(10, 0)))
            .show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = Size::sm();
                    if icon_button(ui, Icon::Back.path(), false).clicked() {
                        self.out.push(Action::CloseForumTopics);
                    }
                    ui.vertical(|ui| {
                        ui.add_space(10.0);
                        ui.spacing_mut().item_spacing.y = 1.0;
                        line(
                            ui,
                            styled(vm.title, Typeface::panel_title(), P::text_primary()),
                        );
                        line(
                            ui,
                            styled(vm.subtitle, Typeface::panel_subtitle(), P::text_secondary()),
                        );
                    });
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
    let (rect, response) = ui.allocate_exact_size(vec2(RAIL - 10.0, FOLDER), Sense::click());
    let enabled = ui.is_enabled();
    response
        .widget_info(|| WidgetInfo::selected(Role::Button, enabled, folder.active, folder.label));
    let painter = ui.painter();
    let fg = if folder.active {
        P::accent_text()
    } else {
        P::text_secondary()
    };
    let bg = match (folder.active, response.hovered() || response.has_focus()) {
        (_, true) => P::surface_hover(),
        (true, false) => P::surface_elevated(),
        (false, false) => P::bg(),
    };
    painter.rect_filled(rect, 10.0, bg);
    if folder.active {
        let bar = Rect::from_center_size(rect.left_center() - vec2(3.5, 0.0), vec2(3.0, 28.0));
        painter.rect_filled(bar, 2.0, P::accent_text());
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
        let bg = if folder.active {
            P::badge_unread()
        } else {
            P::badge_muted()
        };
        let count = folder.unread.to_string();
        let galley = painter.layout_no_wrap(count, Typeface::badge(), P::on_accent());
        let size = vec2((galley.size().x + 10.0).max(17.0), galley.size().y + 2.0);
        let at = Rect::from_min_size(pos2(rect.right() - size.x - 3.0, rect.top() + 3.0), size);
        painter.rect_filled(at, CornerRadius::same(8), bg);
        painter.galley(at.center() - galley.size() / 2.0, galley, P::on_accent());
    }
    pointing(ui, response)
}
