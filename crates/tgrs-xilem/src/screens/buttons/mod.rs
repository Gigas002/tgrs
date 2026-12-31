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
    atoms::button::{PanelButton, PanelLook, panel_button},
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
        buttons.map(|vm| button(vm, panel, theme)).collect()
    };
    (drawn(&place.left), drawn(&place.right))
}

/// How large a button of `panel` is that does this with a `press`.
fn look(panel: Panel, press: &Press, theme: &Theme) -> PanelLook {
    let sizes = theme.spacing;
    match (panel, press) {
        (Panel::Header, press) => {
            let around = sizes.header_button;
            let beside = match press {
                Press::Menu(_) => sizes.header_menu,
                _ => around,
            };
            PanelLook {
                icon: sizes.header_icon,
                padding: [beside, around],
            }
        }
        (Panel::Composer, _) => PanelLook {
            icon: sizes.composer_icon,
            padding: [sizes.composer_button; 2],
        },
        (Panel::Chats, _) => PanelLook {
            padding: [sizes.search_button; 2],
            ..PanelLook::default()
        },
        _ => PanelLook::default(),
    }
}

fn button(vm: ButtonVm, panel: Panel, theme: Theme) -> Any {
    let own = (panel == Panel::Folders).then_some(theme.palette.folder_button);
    let size = look(panel, &vm.press, &theme);
    let look = PanelButton {
        icon: vm.icon.map(Icon::path),
        text: vm.text,
        active: vm.active,
        main: vm.main,
        color: own.filter(|color| color.components[3] > 0.0),
    };
    let drawn = |action: Option<Action>| {
        panel_button(look, size, theme, move |s: &mut AppState| {
            if let Some(action) = &action {
                s.dispatch(action.clone());
            }
        })
    };
    match vm.press {
        Press::Do(action) if matches!(*action, Action::SendComposer) => {
            pointer_area(drawn(Some(*action)), |s: &mut AppState, event| {
                if let AreaEvent::Menu(at) = event {
                    s.open_menu(Menu::Send, at);
                }
            })
            .boxed()
        }
        Press::Do(action) => drawn(Some(*action)),
        Press::Menu(menu) => pointer_area(drawn(None), move |s: &mut AppState, event| {
            if let AreaEvent::Button(place) = event {
                s.open_menu(menu, place);
            }
        })
        .with_button()
        .boxed(),
        Press::Picker => pointer_area(drawn(None), |s: &mut AppState, event| {
            if let AreaEvent::Button(place) = event {
                s.toggle_picker(place);
            }
        })
        .with_button()
        .boxed(),
    }
}

#[cfg(test)]
mod tests;
