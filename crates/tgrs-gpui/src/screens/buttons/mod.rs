//! The buttons the theme puts on a panel.

use gpui::{Anchor, AnyElement, Context, ElementId, MouseButton, MouseDownEvent, div, prelude::*};
use gpui_component::{button::Button, popover::Popover};
use tgrs_app::{
    session::{
        Action, Menu,
        view_model::button::{ButtonVm, Press},
    },
    theme::panels::{Panel, Side},
};
use tgrs_gpui_ui::{
    atoms::button::{PanelButton, PanelLook, panel_button},
    tokens::{Control, NightPalette as P, Outlined, Size},
};

use super::context_menu::{Seen, watch};
use crate::app::TelegramApp;

/// The buttons at the left and at the right of a panel.
pub(super) type Buttons = (Vec<AnyElement>, Vec<AnyElement>);

impl TelegramApp {
    /// The buttons of `panel` that have something to do now.
    pub(super) fn buttons(&self, panel: Panel, cx: &mut Context<Self>) -> Buttons {
        let place = self.settings.theme.panels.get(panel);
        let mut drawn = |buttons, last| {
            let buttons = self.session.buttons_vm(buttons).into_iter().enumerate();
            let draw = |(at, vm): (usize, ButtonVm)| {
                let id = (panel.name(), 2 * at + usize::from(last));
                let own = (panel == Panel::Folders).then(P::folder_button);
                let button = PanelButton {
                    icon: vm.icon.map(|icon| icon.path()),
                    text: vm.text.map(Into::into),
                    active: vm.active,
                    main: vm.main,
                    color: own.filter(|color| color.a > 0.0),
                };
                let button = panel_button(id, button, look(panel, &vm.press), cx);
                let corner = picker_corner(panel, place.side, last);
                self.button(id.into(), button, vm.press, corner, cx)
            };
            buttons.map(draw).collect()
        };
        (drawn(&place.left, false), drawn(&place.right, true))
    }

    /// `button`, which does `press`; the picker opens at `corner` of it.
    fn button(
        &self,
        id: ElementId,
        button: Button,
        press: Press,
        corner: Anchor,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match press {
            Press::Do(action) => {
                let is_send = matches!(action.as_ref(), Action::SendComposer);
                let button = button.on_click(cx.listener(move |this, _, _, cx| {
                    this.dispatch(action.as_ref().clone(), cx);
                }));
                if is_send {
                    div()
                        .on_mouse_down(
                            MouseButton::Right,
                            cx.listener(|this, ev: &MouseDownEvent, window, cx| {
                                cx.stop_propagation();
                                this.open_menu(Menu::Send, ev.position, window, cx);
                            }),
                        )
                        .child(button)
                        .into_any_element()
                } else {
                    button.into_any_element()
                }
            }
            Press::Menu(menu) => {
                let seen = Seen::default();
                let place = div().relative().flex_shrink_0();
                let place = place.child(watch(&seen));
                let button = button.on_click(cx.listener(move |this, _, window, cx| {
                    this.open_menu_at(menu, seen.get(), window, cx);
                }));
                place.child(button).into_any_element()
            }
            Press::Picker => self.picker(id, button, corner, cx),
        }
    }

    /// `button`, which opens the emoji, stickers and GIFs.
    fn picker(
        &self,
        id: ElementId,
        button: Button,
        corner: Anchor,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let app = cx.weak_entity();
        Popover::new(ElementId::NamedChild(id.into(), "picker".into()))
            .anchor(corner)
            .trigger(button)
            .open(self.session.composer.picker.open)
            .on_open_change(cx.listener(|this, open: &bool, _, cx| {
                if this.session.composer.picker.open != *open {
                    this.dispatch(Action::TogglePicker, cx);
                }
            }))
            .p_0()
            .outlined(&Control::Menu.style())
            .content(move |_, _, cx| {
                app.update(cx, |this, cx| {
                    let picker = this.session.composer_vm().picker;
                    picker.map(|p| this.render_picker(p, cx))
                })
                .ok()
                .flatten()
                .unwrap_or_else(div)
            })
            .into_any_element()
    }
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

/// The corner of a button from which the picker has the most space: `last` for the buttons
/// at the right of `panel`, which is at `side`.
const fn picker_corner(panel: Panel, side: Side, last: bool) -> Anchor {
    // Those of the folders are above and below them
    let (right, bottom) = match panel {
        Panel::Folders => (matches!(side, Side::Right), last),
        _ => (last, matches!(side, Side::Bottom)),
    };
    match (bottom, right) {
        (false, false) => Anchor::TopLeft,
        (false, true) => Anchor::TopRight,
        (true, false) => Anchor::BottomLeft,
        (true, true) => Anchor::BottomRight,
    }
}

#[cfg(test)]
mod tests;
