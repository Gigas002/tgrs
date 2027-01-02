//! The menu of a chat, a message or the send button, at the pointer or a button, drawn from the
//! session's [`MenuVm`](tgrs_app::session::view_model::menu::MenuVm).

use tgrs_app::session::{Action, view_model::menu::MenuItem};
use tgrs_assets::Icon;
use tgrs_xilem_ui::molecules::menu::{Menu, MenuEntry, MenuEvent, menu};
use xilem::WidgetView;

use super::Any;
use crate::state::AppState;

#[cfg(test)]
mod tests;

fn entry(item: &MenuItem) -> MenuEntry {
    MenuEntry {
        icon: item.icon.map(Icon::path),
        label: item.label.clone(),
        danger: item.danger,
        divided: item.divided,
        submenu: item.submenu.iter().map(entry).collect(),
    }
}

/// The open menu, over all of the window.
pub(super) fn context_menu(state: &AppState) -> Option<Any> {
    let vm = state.session.menu_vm()?;
    let shown = Menu {
        reactions: vm.reactions.iter().map(|(emoji, _)| *emoji).collect(),
        more: vm.more_reactions.as_ref().map(|_| Icon::ExpandLight.path()),
        entries: vm.items.iter().map(entry).collect(),
        arrow: Icon::Submenu.path(),
    };
    let chosen = move |event| match event {
        MenuEvent::Reaction(at) => Some(vm.reactions.get(at)?.1.clone()),
        MenuEvent::MoreReactions => vm.more_reactions.clone(),
        MenuEvent::Entry(at, beside) => {
            let item = vm.items.get(at)?;
            let item = beside.map_or(Some(item), |at| item.submenu.get(at))?;
            Some(item.action.clone())
        }
        MenuEvent::Close => Some(Action::CloseMenu),
        MenuEvent::Escape(_) => None,
    };
    let shown = menu(
        shown,
        state.menu_at,
        state.theme,
        move |state: &mut AppState, event| {
            if let MenuEvent::Escape(closes) = event {
                state.menu_escaped(closes);
            } else if let Some(action) = chosen(event) {
                state.dispatch(action);
            }
        },
    );
    Some(shown.boxed())
}
