//! The menu of a chat or a message at the pointer, drawn from the session's
//! [`MenuVm`](tgrs_app::session::view_model::menu::MenuVm), with the reactions above it.

use rune::{Align, El, Side, col, el, row};
use tgrs_app::session::Action;
use tgrs_assets::Icon;
use tgrs_rune_ui::{
    atoms::button::{emoji_button, menu_item},
    tokens::{Control, NightPalette as P, Size, Style},
};

use crate::app::{TelegramApp, run};

/// Between the reactions and the sides of a menu.
const REACTIONS_PADDING: f32 = 6.0;

impl TelegramApp {
    pub(crate) fn context_menu(&self) -> Option<El> {
        let vm = self.session.menu_vm()?;
        let mut menu = popup("menu")
            .role("menu")
            .min_w(Size::menu_min_width())
            .px(Size::menu_padding_x())
            .py(Size::menu_padding_y());
        if !vm.reactions.is_empty() {
            let reactions = vm
                .reactions
                .into_iter()
                .map(|(emoji, action)| emoji_button(emoji, 30.0).key(emoji).on_press(run(action)));
            let line = el().w_full().h(1.0).my(4.0).fill(P::separator());
            // They stay off the sides where the entries reach them
            let inset = (REACTIONS_PADDING - Size::menu_padding_x()).max(0.0);
            menu = menu
                .child(row().px(inset).gap(4.0).children(reactions))
                .child(line);
        }
        let items = vm.items.into_iter().enumerate().map(|(i, item)| {
            let entry = menu_item(item.icon.map(Icon::path), item.label, item.danger)
                .key(format!("entry {i}"))
                .on_press(run(item.action));
            if i == 0 { entry.autofocus() } else { entry }
        });
        let menu = menu
            .child(col().focus_group().children(items))
            .anchored_rect(self.menu_at, Side::Bottom, Align::Start, 2.0)
            .modal(true, |app: &mut Self| app.dispatch(Action::CloseMenu));
        Some(menu)
    }
}

/// A panel over the rest of the window.
pub(crate) fn popup(key: &'static str) -> El {
    let popup = col()
        .key(key)
        .padding(6.0)
        .radius(10.0)
        .fill(P::surface())
        .border(1.0, P::popover_border());
    // Its padding and `hover` are those of the menu's entries
    let style = Style {
        padding: None,
        hover: None,
        ..Control::Menu.style()
    };
    style.on(popup).shadow(4.0, 16.0, P::bg().alpha(0.5))
}

#[cfg(test)]
mod tests;
