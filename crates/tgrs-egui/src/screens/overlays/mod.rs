//! The right-hand drawer: whatever overlay is open, drawn from the session's generic
//! [`DrawerVm`].

use egui::{Align, CentralPanel, Frame, Layout, Margin, Panel, ScrollArea, Ui, Vec2};
use tgrs_app::session::{
    Action, Input,
    view_model::drawer::{DrawerRow, DrawerTab, DrawerVm, ProfileHeaderVm},
};
use tgrs_assets::Icon;
use tgrs_egui_ui::{
    atoms::{
        avatar::{Avatar, Face, avatar},
        button::{ButtonKind, chip, icon_button, text_button},
        label::{label, line, strong, styled, text},
        text_box::Look,
    },
    molecules::row::{person_row, two_line_row},
    tokens::{NightPalette as P, Size, Typeface},
};

use crate::app::TelegramApp;

/// Width of the drawer.
const DRAWER: f32 = 340.0;

impl TelegramApp {
    pub(crate) fn drawer(&mut self, ui: &mut Ui) {
        let Some(mut vm) = self.session.drawer_vm() else {
            return;
        };
        let pane = |margin| Frame::new().fill(P::surface()).inner_margin(margin);
        Panel::right("drawer")
            .exact_size(DRAWER)
            .resizable(false)
            .frame(pane(Margin::ZERO))
            .show(ui, |ui| {
                Panel::top("drawer-title")
                    .exact_size(56.0)
                    .frame(pane(Margin::symmetric(14, 0)))
                    .show(ui, |ui| {
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if icon_button(ui, Icon::Close.path(), false).clicked() {
                                self.out.push(Action::CloseOverlay);
                            }
                            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                                ui.spacing_mut().item_spacing.y = 1.0;
                                let one = vm.subtitle.is_empty();
                                ui.add_space(if one { 18.0 } else { 10.0 });
                                let title = std::mem::take(&mut vm.title);
                                line(
                                    ui,
                                    styled(title, Typeface::panel_title(), P::text_primary()),
                                );
                                if !one {
                                    let subtitle = std::mem::take(&mut vm.subtitle);
                                    line(
                                        ui,
                                        styled(
                                            subtitle,
                                            Typeface::panel_subtitle(),
                                            P::text_secondary(),
                                        ),
                                    );
                                }
                            });
                        });
                    });
                let margin = Margin::same(Size::md() as i8);
                CentralPanel::default().frame(pane(margin)).show(ui, |ui| {
                    ScrollArea::vertical()
                        .auto_shrink(false)
                        .show(ui, |ui| self.drawer_body(ui, vm));
                });
            });
    }

    fn drawer_body(&mut self, ui: &mut Ui, vm: DrawerVm) {
        if let Some(profile) = vm.profile {
            self.profile_header(ui, profile);
        }
        if !vm.tabs.is_empty() {
            self.chips(ui, vm.tabs);
        }
        for words in vm.lines {
            label(ui, text(words, Size::small(), P::text_secondary()));
        }
        if let Some(input) = vm.input {
            let value = self.session.overlay.input().unwrap_or_default().to_owned();
            self.text_box(ui, Input::Overlay, &value, input.placeholder, Look::Field);
            if !input.hint.is_empty() {
                label(ui, text(input.hint, Size::small(), P::text_secondary()));
            }
        }
        if let Some(notice) = vm.notice {
            ui.add_space(14.0);
            label(ui, text(notice, Size::small(), P::text_secondary()));
            ui.add_space(14.0);
        }
        for row in vm.bulk.into_iter().chain(vm.rows) {
            self.drawer_row(ui, row);
        }
        if !vm.grid.is_empty() {
            ui.add_space(Size::sm());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::splat(5.0);
                for tile in vm.grid {
                    let caption = [tile.label.as_str()];
                    let clicked = self
                        .tile(ui, 90.0, tile.image.as_deref(), &caption)
                        .clicked();
                    if let Some(action) = tile.action.filter(|_| clicked) {
                        self.out.push(action);
                    }
                }
            });
        }
        if let Some(footer) = vm.footer {
            ui.add_space(Size::sm());
            ui.vertical_centered_justified(|ui| {
                let clicked = text_button(ui, footer.title, ButtonKind::Quiet).clicked();
                if let Some(action) = footer.action.filter(|_| clicked) {
                    self.out.push(action);
                }
            });
        }
        if let Some((heading, members)) = vm.members {
            ui.add_space(Size::md());
            ui.separator();
            ui.label(strong(heading, Size::small(), P::accent_text()));
            for m in members {
                let face = Avatar {
                    face: Face::Text(&m.initials),
                    color: P::peer(m.user_id),
                    online: m.online,
                };
                person_row(ui, face, &m.name, &m.status, m.role.as_deref());
            }
        }
    }

    fn drawer_row(&mut self, ui: &mut Ui, row: DrawerRow) {
        let icon = row.icon.map(Icon::path);
        let clickable = row.action.is_some();
        let draw =
            |ui: &mut Ui| two_line_row(ui, icon, &row.title, &row.subtitle, clickable).clicked();
        let clicked = if row.sides.len() == 1 {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.set_max_height(0.0);
                self.chip(ui, row.sides);
                ui.with_layout(Layout::top_down(Align::Min), draw).inner
            })
            .inner
        } else {
            let clicked = draw(ui);
            // Several don't fit beside the row
            if !row.sides.is_empty() {
                self.chips(ui, row.sides);
            }
            clicked
        };
        if let Some(action) = row.action.filter(|_| clicked) {
            self.out.push(action);
        }
    }

    fn chips(&mut self, ui: &mut Ui, tabs: Vec<DrawerTab>) {
        ui.horizontal_wrapped(|ui| self.chip(ui, tabs));
    }

    fn chip(&mut self, ui: &mut Ui, tabs: Vec<DrawerTab>) {
        for tab in tabs {
            if chip(ui, tab.label, tab.active).clicked() {
                self.out.push(tab.action);
            }
        }
    }

    fn profile_header(&mut self, ui: &mut Ui, p: ProfileHeaderVm) {
        ui.vertical_centered(|ui| {
            if let Some(path) = &p.avatar {
                let _ = self.picture(path);
            }
            let face = Avatar {
                face: match &p.avatar {
                    Some(path) => Face::File(path),
                    None => Face::Text(&p.initials),
                },
                color: P::peer(p.chat_id),
                online: false,
            };
            avatar(ui, face, 72.0);
            label(ui, strong(p.name, Size::heading(), P::text_primary()));
            if !p.status.is_empty() {
                label(ui, text(p.status, Size::small(), P::text_secondary()));
            }
        });
        ui.spacing_mut().item_spacing.y = 1.0;
        for (name, value) in p.fields {
            ui.label(text(name, Size::small(), P::text_secondary()));
            label(ui, text(value, Size::small(), P::text_primary()));
            ui.add_space(3.0);
        }
        ui.spacing_mut().item_spacing.y = Size::xs();
        self.chips(ui, p.buttons);
        ui.add_space(Size::sm());
    }
}
