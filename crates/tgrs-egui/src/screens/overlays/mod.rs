//! The right-hand drawer: whatever overlay is open, drawn from the session's generic
//! [`DrawerVm`].

use egui::{
    Align, CentralPanel, Frame, Id, Layout, Margin, Order, Panel, Rect, ScrollArea, Sense, Stroke,
    Ui, Vec2,
};
use tgrs_app::{
    session::{
        Action, Input,
        view_model::drawer::{DrawerRow, DrawerTab, DrawerVm, ProfileHeaderVm},
    },
    theme::panels,
};
use tgrs_assets::Icon;
use tgrs_egui_ui::{
    atoms::{
        avatar::{Avatar, Face, avatar},
        button::{ButtonKind, chip, icon_button, text_button},
        label::{label, strong, text},
        text_box::Look,
    },
    molecules::{
        self,
        row::{person_row, two_line_row},
    },
    tokens::{NightPalette as P, Size},
};

use super::title_lines;
use crate::app::TelegramApp;

impl TelegramApp {
    pub(crate) fn drawer(&mut self, ui: &mut Ui, panel: Panel) {
        let Some(vm) = self.session.drawer_vm() else {
            return;
        };
        let pane = |margin| Frame::new().fill(P::surface()).inner_margin(margin);
        panel.frame(pane(Margin::ZERO)).show(ui, |ui| {
            self.drawer_contents(ui, vm);
        });
    }

    /// Renders the active non-profile overlay in a centered dimmed modal layer when
    /// `[panels.info] mode = "modal"`.
    pub(crate) fn modal_overlay(&mut self, ui: &mut Ui) {
        if !self.session.modal_overlay(&self.settings.theme.panels) {
            return;
        }
        let Some(vm) = self.session.drawer_vm() else {
            return;
        };
        let screen = ui.ctx().content_rect();
        let backdrop = egui::Area::new(Id::unique("tgrs-modal-backdrop"))
            .order(Order::Middle)
            .fixed_pos(screen.min)
            .show(ui.ctx(), |ui| {
                let (rect, resp) = ui.allocate_exact_size(screen.size(), Sense::click());
                ui.painter()
                    .rect_filled(rect, 0.0, P::bg().gamma_multiply(0.6));
                resp
            })
            .inner;
        if backdrop.clicked() {
            self.out.push(Action::CloseOverlay);
        }
        let max_w = 440.0_f32.min(screen.width() - 32.0).max(260.0);
        let max_h = (screen.height() * 0.8).clamp(240.0, 560.0);
        let card_rect = Rect::from_center_size(screen.center(), Vec2::new(max_w, max_h));
        egui::Area::new(Id::unique("tgrs-modal-card"))
            .order(Order::Foreground)
            .fixed_pos(card_rect.min)
            .show(ui.ctx(), |ui| {
                ui.set_min_size(card_rect.size());
                ui.set_max_size(card_rect.size());
                Frame::new()
                    .fill(P::surface())
                    .stroke(Stroke::new(1.0, P::popover_border()))
                    .corner_radius(12.0)
                    .show(ui, |ui| {
                        ui.set_min_size(card_rect.size());
                        ui.set_max_size(card_rect.size());
                        self.drawer_contents(ui, vm);
                    });
            });
    }

    fn drawer_contents(&mut self, ui: &mut Ui, mut vm: DrawerVm) {
        let pane = |margin| Frame::new().fill(P::surface()).inner_margin(margin);
        let height = self.settings.theme.panels.get(panels::Panel::Header).size;
        let back = vm.back.take();
        Panel::top("drawer-title")
            .exact_size(height)
            .frame(pane(Margin::symmetric(14, 0)))
            .show(ui, |ui| {
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    if let Some(back_action) = back
                        && icon_button(ui, Icon::Back.path(), false).clicked()
                    {
                        self.out.push(back_action);
                    }
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if icon_button(ui, Icon::Close.path(), false).clicked() {
                            self.out.push(Action::CloseOverlay);
                        }
                        let title = std::mem::take(&mut vm.title);
                        let subtitle = std::mem::take(&mut vm.subtitle);
                        let color = P::text_secondary();
                        molecules::title::title(ui, 0.0, title_lines(title, subtitle, color));
                    });
                });
            });
        let margin = Margin::same(Size::md() as i8);
        CentralPanel::default().frame(pane(margin)).show(ui, |ui| {
            ScrollArea::vertical()
                .auto_shrink(false)
                .show(ui, |ui| self.drawer_body(ui, vm));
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
