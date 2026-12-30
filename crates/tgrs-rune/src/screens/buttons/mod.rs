//! The buttons the theme puts on a panel.

use rune::{Align, Color, El, PointerPress, Tx};
use tgrs_app::{
    session::{
        Action, Menu,
        view_model::button::{ButtonVm, Press},
    },
    theme::panels::{Panel, Side},
};
use tgrs_rune_ui::{
    atoms::button::{PanelButton, PanelLook, panel_button},
    tokens::{NightPalette as P, Size},
};

use crate::app::{TIMELINE, TelegramApp, run};

/// The panels with buttons, first those where the picker is looked for first.
const PANELS: [Panel; 4] = [Panel::Composer, Panel::Header, Panel::Chats, Panel::Folders];

/// Where something opens: at the element with this key, at this side of it.
#[derive(Debug, PartialEq)]
pub(super) struct Spot {
    pub(super) key: String,
    pub(super) side: rune::Side,
    pub(super) align: Align,
}

/// What Rune calls a button: `last` for those at the right of `panel`.
fn button_key(panel: Panel, last: bool, at: usize) -> String {
    let end = if last { "right" } else { "left" };
    format!("{} {end} {at}", panel.name())
}

impl TelegramApp {
    /// The buttons at the left and at the right of `panel` that have something to do now.
    pub(super) fn buttons(&self, panel: Panel) -> [Vec<El>; 2] {
        [false, true].map(|last| {
            let buttons = self.buttons_vm(panel, last).into_iter().enumerate();
            let draw = |(at, vm): (usize, ButtonVm)| {
                let look = look(panel, &vm.press);
                let own = (panel == Panel::Folders).then(P::folder_button);
                let color = own.filter(|color| color.a > 0.0);
                button(button_key(panel, last, at), vm, look, color)
            };
            buttons.map(draw).collect()
        })
    }

    fn buttons_vm(&self, panel: Panel, last: bool) -> Vec<ButtonVm> {
        let place = self.settings.theme.panels.get(panel);
        let buttons = if last { &place.right } else { &place.left };
        self.session.buttons_vm(buttons)
    }

    /// Where the picker opens: at its button, or at the composer or the messages when a
    /// shortcut opens it and no panel has the button.
    pub(super) fn picker_spot(&self) -> Spot {
        let panels = &self.settings.theme.panels;
        let sides = [Side::Left, Side::Right, Side::Top, Side::Bottom];
        let shown: Vec<Panel> = sides
            .into_iter()
            .flat_map(|side| self.session.panels_at(panels, side))
            .collect();
        for panel in PANELS.into_iter().filter(|panel| shown.contains(panel)) {
            for last in [false, true] {
                let buttons = self.buttons_vm(panel, last);
                if let Some(at) = buttons.iter().position(|vm| vm.press == Press::Picker) {
                    let key = button_key(panel, last, at);
                    return spot(key, panel, panels.get(panel).side, last);
                }
            }
        }
        let side = panels.get(Panel::Composer).side;
        let key = if shown.contains(&Panel::Composer) {
            Panel::Composer.name()
        } else {
            TIMELINE
        };
        spot(key.to_owned(), Panel::Composer, side, true)
    }
}

/// The side of a button with the most space: `last` for those at the right of `panel`,
/// which is at `side`.
fn spot(key: String, panel: Panel, side: Side, last: bool) -> Spot {
    let side = match (panel, side) {
        // Those of the folders are above and below them
        (Panel::Folders, Side::Right) => rune::Side::Left,
        (Panel::Folders, _) => rune::Side::Right,
        (_, Side::Bottom) => rune::Side::Top,
        _ => rune::Side::Bottom,
    };
    let align = if last { Align::End } else { Align::Start };
    Spot { key, side, align }
}

/// How large a button of `panel` is that does this with a `press`.
fn look(panel: Panel, press: &Press) -> PanelLook {
    match (panel, press) {
        (Panel::Header, press) => {
            let around = Size::header_button();
            let beside = match press {
                Press::Menu(_) => Size::header_menu(),
                _ => around,
            };
            PanelLook {
                icon: Size::header_icon(),
                padding: [beside, around],
            }
        }
        (Panel::Composer, _) => PanelLook {
            icon: Size::composer_icon(),
            padding: [Size::composer_button(); 2],
        },
        (Panel::Chats, _) => PanelLook {
            padding: [Size::search_button(); 2],
            ..PanelLook::default()
        },
        _ => PanelLook::default(),
    }
}

fn button(key: String, vm: ButtonVm, look: PanelLook, color: Option<Color>) -> El {
    let button = PanelButton {
        icon: vm.icon.map(|icon| icon.path()),
        text: vm.text,
        active: vm.active,
        main: vm.main,
        color,
    };
    let button = panel_button(button, look);
    let button = button.key(key.clone());
    match vm.press {
        Press::Do(action) => {
            let is_send = matches!(action.as_ref(), Action::SendComposer);
            let button = button.on_press(run(*action));
            if is_send {
                button.on_secondary_press(|app: &mut TelegramApp, at: PointerPress, _: &mut Tx| {
                    app.open_menu(Menu::Send, [at.x, at.y, 0.0, 0.0]);
                })
            } else {
                button
            }
        }
        Press::Picker => button.on_press(run(Action::TogglePicker)),
        Press::Menu(menu) => button.on_press(move |_: &mut TelegramApp, tx: &mut Tx| {
            tx.read_layout(key.clone(), move |app: &mut TelegramApp, rect, _| {
                app.open_menu(menu, rect.unwrap_or_default());
            });
        }),
    }
}

#[cfg(test)]
mod tests;
