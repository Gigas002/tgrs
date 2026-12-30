//! The buttons the theme puts on a panel.

use tgrs_app::{
    session::{
        Action, Menu,
        view_model::button::{ButtonVm, Press},
    },
    theme::panels::Panel,
};
use tgrs_assets::Icon;
use tgrs_xilem_ui::{
    atoms::button::{PanelButton, panel_button},
    pointer_area::{AreaEvent, pointer_area},
    tokens::Theme,
};
use xilem::WidgetView;

use super::Any;
use crate::state::AppState;

/// The buttons at the left and at the right of `panel` that have something to do now.
pub(super) fn buttons(state: &AppState, panel: Panel, theme: Theme) -> (Vec<Any>, Vec<Any>) {
    let place = state.settings.theme.panels.get(panel);
    let drawn = |buttons| {
        let buttons = state.session.buttons_vm(buttons).into_iter();
        buttons.map(|vm| button(vm, theme)).collect()
    };
    (drawn(&place.left), drawn(&place.right))
}

fn button(vm: ButtonVm, theme: Theme) -> Any {
    let look = PanelButton {
        icon: vm.icon.map(Icon::path),
        text: vm.text,
        active: vm.active,
        main: vm.main,
    };
    // Menus and the picker open in the info panel's place, not at the button
    let action = match vm.press {
        Press::Do(action) => *action,
        Press::Menu(menu) => Action::OpenMenu(menu),
        Press::Picker => Action::TogglePicker,
    };
    let is_send = matches!(action, Action::SendComposer);
    let btn = panel_button(look, theme, move |s: &mut AppState| {
        s.dispatch(action.clone());
    });
    if is_send {
        pointer_area(btn, |s: &mut AppState, event| {
            if event == AreaEvent::Menu {
                s.dispatch(Action::OpenMenu(Menu::Send));
            }
        })
        .boxed()
    } else {
        btn.boxed()
    }
}

#[cfg(test)]
mod tests;
