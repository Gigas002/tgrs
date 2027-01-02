//! The menu of a chat or a message at the pointer, drawn from the session's
//! [`MenuVm`](tgrs_app::session::view_model::menu::MenuVm), with the reactions above it.

use rune::{Align, El, Side, col, el, row};
use tgrs_app::session::{Action, view_model::menu::MenuItem};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_rune_ui::{
    atoms::button::{emoji_button, menu_arrow, menu_item, menu_line},
    molecules::reaction_strip::{emoji_tile, menu_corner, more_tile, over_menu},
    tokens::{Control, NightPalette as P, Size, Style},
};

use crate::app::{TelegramApp, run};

/// Between a menu and the pointer, or the button that opened it.
const GAP: f32 = 2.0;
/// Between the reactions and the sides of a menu.
const REACTIONS_PADDING: f32 = 6.0;

impl TelegramApp {
    pub(crate) fn context_menu(&self) -> Option<El> {
        let vm = self.session.menu_vm()?;
        let mut menu = entries("menu");
        let strip = vm.more_reactions.map(|more| {
            let reactions = vm.reactions.iter();
            let tiles = reactions.map(|(emoji, action)| {
                let tile = emoji_tile(emoji).key(*emoji);
                tile.on_press(run(action.clone()))
            });
            let arrow = more_tile(Icon::ExpandLight.path(), t!("menu-more-reactions"));
            let mut tiles: Vec<_> = tiles.collect();
            tiles.push(arrow.key("more reactions").on_press(run(more)));
            tiles
        });
        if strip.is_none() && !vm.reactions.is_empty() {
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
        let submenu = self.submenu.and_then(|at| {
            let items = &vm.items.get(at)?.submenu;
            let items = items.iter().enumerate();
            let items = items.map(|(i, item)| entry(item).key(format!("sub-entry {i}")));
            let submenu = entries("submenu").child(col().focus_group().children(items));
            Some(submenu.anchored(key(at), Side::Right, Align::Start, 0.0))
        });
        let items = vm.items.iter().enumerate().flat_map(|(i, item)| {
            let opens = !item.submenu.is_empty();
            let entry = entry(item).key(key(i)).on_hover(move |app: &mut Self| {
                app.submenu = opens.then_some(i);
            });
            let entry = if opens {
                entry.on_press(move |app: &mut Self| app.submenu = Some(i))
            } else {
                entry
            };
            let entry = if i == 0 { entry.autofocus() } else { entry };
            let line = item.divided.then(|| menu_line().key(format!("line {i}")));
            line.into_iter().chain([entry])
        });
        let menu = menu
            .child(col().focus_group().children(items))
            .children(submenu);
        let (menu, [left, top]) = match strip {
            Some(tiles) => (over_menu(menu, tiles), menu_corner()),
            None => (menu, [0.0; 2]),
        };
        let menu = match self.menu_at {
            // One that has no room under the pointer nor over it is moved into the window, which
            // Rune does only along the side that something is at
            [x, y, 0.0, 0.0] => el().pb(2.0 * GAP).child(menu).anchored_rect(
                [x - left, y - top + GAP, 0.0, top],
                Side::Right,
                Align::Start,
                0.0,
            ),
            button => menu.anchored_rect(button, Side::Bottom, Align::Start, GAP),
        };
        Some(menu.modal(true, |app: &mut Self| app.dispatch(Action::CloseMenu)))
    }
}

/// The key of an entry of the menu.
fn key(at: usize) -> String {
    format!("entry {at}")
}

/// An empty menu.
fn entries(key: &'static str) -> El {
    popup(key)
        .role("menu")
        .min_w(Size::menu_min_width())
        .px(Size::menu_padding_x())
        .py(Size::menu_padding_y())
}

/// An entry of a menu.
fn entry(item: &MenuItem) -> El {
    let shown = menu_item(item.icon.map(Icon::path), &*item.label, item.danger);
    let shown = if item.submenu.is_empty() {
        shown
    } else {
        menu_arrow(shown, Icon::Submenu.path())
    };
    shown.on_press(run(item.action.clone()))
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
