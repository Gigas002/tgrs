//! The menu of a chat or a message at the pointer, drawn from the session's
//! [`MenuVm`](tgrs_app::session::view_model::menu::MenuVm), with the reactions above it.

use egui::{Id, LayerId, Order, Popup, PopupCloseBehavior, PopupKind, Ui};
use tgrs_app::session::{Action, Menu};
use tgrs_assets::Icon;
use tgrs_egui_ui::atoms::button::{emoji_button, menu_item, menu_width};

use crate::app::{OpenMenu, TelegramApp};

/// Narrowest menu.
const MIN_WIDTH: f32 = 200.0;

impl TelegramApp {
    /// Opens the menu of a chat or a message at the pointer.
    pub(crate) fn open_menu(&mut self, ui: &Ui, menu: Menu) {
        let at = ui.input(|i| i.pointer.latest_pos()).unwrap_or_default();
        let before = match self.menu {
            Some(open) => open.before,
            None => ui.memory(|memory| memory.focused()),
        };
        self.menu = Some(OpenMenu {
            at,
            new: true,
            before,
        });
        self.out.push(Action::OpenMenu(menu));
    }

    pub(crate) fn context_menu(&mut self, ui: &Ui) {
        let (Some(vm), Some(menu)) = (self.session.menu_vm(), self.menu.as_mut()) else {
            return;
        };
        let first = std::mem::take(&mut menu.new);
        let mut open = true;
        let layer = LayerId::new(Order::Foreground, Id::unique("tgrs-menu-layer"));
        let popup = Popup::new(Id::unique("tgrs-menu"), ui.ctx().clone(), menu.at, layer);
        popup
            .kind(PopupKind::Menu)
            .open_bool(&mut open)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .show(|ui| {
                let labels = vm.items.iter().map(|item| item.label.as_str());
                ui.set_width(menu_width(ui, labels).max(MIN_WIDTH));
                if !vm.reactions.is_empty() {
                    ui.horizontal(|ui| {
                        for (emoji, action) in vm.reactions {
                            if emoji_button(ui, emoji, 30.0).clicked() {
                                self.out.push(action);
                            }
                        }
                    });
                    ui.separator();
                }
                for (i, item) in vm.items.into_iter().enumerate() {
                    let entry = menu_item(ui, item.icon.map(Icon::path), item.label, item.danger);
                    if first && i == 0 {
                        entry.request_focus();
                    }
                    if entry.clicked() {
                        self.out.push(item.action);
                    }
                }
            });
        let replaced = self.out.iter().any(|a| matches!(a, Action::OpenMenu(_)));
        if !open && !replaced {
            self.out.push(Action::CloseMenu);
        }
    }
}
