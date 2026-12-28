//! The buttons the theme puts on a panel.

use egui::{Response, Ui, Vec2, vec2};
use tgrs_app::{
    session::{
        Action, Menu,
        view_model::button::{ButtonVm, Press},
    },
    theme::{
        buttons::Button,
        panels::{Panel, Place},
    },
};
use tgrs_egui_ui::atoms::button::{PanelButton, panel_button};

use crate::app::TelegramApp;

fn drawn(vm: &ButtonVm) -> PanelButton<'_> {
    PanelButton {
        icon: vm.icon.map(|icon| icon.path()),
        text: vm.text.as_deref(),
        active: vm.active,
        main: vm.main,
    }
}

/// How big `buttons` are beside each other, with a gap after each.
pub(super) fn buttons_size(ui: &Ui, buttons: &[ButtonVm]) -> Vec2 {
    let gap = ui.spacing().item_spacing.x;
    buttons.iter().fold(Vec2::ZERO, |all, vm| {
        let size = drawn(vm).size(ui);
        vec2(all.x + size.x + gap, all.y.max(size.y))
    })
}

impl TelegramApp {
    /// The buttons at the left or the right of `panel` that have something to do now.
    pub(super) fn buttons_of(&self, panel: Panel, side: fn(&Place) -> &[Button]) -> Vec<ButtonVm> {
        let place = self.settings.theme.panels.get(panel);
        self.session.buttons_vm(side(place))
    }

    /// Draws `buttons` one after another as `ui` lays them out. The picker opens at its
    /// button, whose response this returns.
    pub(super) fn buttons<'a>(
        &mut self,
        ui: &mut Ui,
        buttons: impl IntoIterator<Item = &'a ButtonVm>,
    ) -> Option<Response> {
        let mut picker = None;
        for vm in buttons {
            let response = panel_button(ui, &drawn(vm));
            let clicked = response.clicked();
            let secondary = response.secondary_clicked();
            match &vm.press {
                Press::Do(action)
                    if secondary && matches!(action.as_ref(), Action::SendComposer) =>
                {
                    self.open_menu(ui, Menu::Send);
                }
                Press::Do(action) if clicked => self.out.push(action.as_ref().clone()),
                Press::Menu(menu) if clicked => self.open_menu(ui, *menu),
                Press::Picker => picker = Some(response),
                Press::Do(_) | Press::Menu(_) => {}
            }
        }
        picker
    }
}
