//! The menu of a chat or a message at the pointer, drawn from the session's
//! [`MenuVm`](tgrs_app::session::view_model::menu::MenuVm), with the reactions above it.

use gpui::{
    Context, DismissEvent, Div, Focusable, MouseButton, Pixels, Point, Window, anchored, deferred,
    div, prelude::*, px,
};
use gpui_component::menu::PopupMenu;
use tgrs_app::session::{Action, Menu};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::button::menu_item,
    tokens::{Control, NightPalette, Outlined},
};

use crate::app::TelegramApp;

/// Narrowest menu.
const MIN_WIDTH: f32 = 200.0;

impl TelegramApp {
    /// Opens the menu of a chat or a message at `position`.
    pub(crate) fn open_menu(
        &mut self,
        menu: Menu,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.dispatch(Action::OpenMenu(menu), cx);
        let Some(vm) = self.session.menu_vm() else {
            return;
        };
        let app = cx.weak_entity();
        let before = window.focused(cx);
        let popup = PopupMenu::build(window, cx, |mut popup, _, _| {
            popup = popup.min_w(px(MIN_WIDTH));
            if let Some(handle) = before {
                popup = popup.action_context(handle);
            }
            for item in vm.items {
                let app = app.clone();
                let action = item.action;
                let entry = menu_item(item.icon.map(Icon::path), item.label, item.danger).on_click(
                    move |_, _, cx| {
                        let _ = app.update(cx, |this, cx| this.dispatch(action.clone(), cx));
                    },
                );
                popup = popup.item(entry);
            }
            popup
        });
        let closing = cx.subscribe(&popup, |this, _, _: &DismissEvent, cx| {
            this.dispatch(Action::CloseMenu, cx);
        });
        // After the click, which would give the focus to what was clicked
        let handle = popup.focus_handle(cx);
        window.defer(cx, move |window, cx| window.focus(&handle, cx));
        self.menu = Some((popup, position, closing));
    }

    pub(crate) fn render_context_menu(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let (popup, position, _) = self.menu.as_ref()?;
        let (popup, position) = (popup.clone(), *position);
        let vm = self.session.menu_vm()?;
        let style = Control::Menu.style();
        let reactions = (!vm.reactions.is_empty()).then(|| reaction_strip(vm.reactions, cx));

        Some(
            deferred(
                anchored()
                    .position(position)
                    .snap_to_window_with_margin(px(8.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_start()
                            .gap(px(6.))
                            .children(reactions)
                            .child(
                                div()
                                    .rounded(style.radius.unwrap_or_default())
                                    .outlined(&style)
                                    .child(popup),
                            ),
                    ),
            )
            .priority(3)
            .into_any_element(),
        )
    }
}

/// The quick reactions, in a pill of their own as in Telegram Desktop.
fn reaction_strip(reactions: Vec<(&'static str, Action)>, cx: &mut Context<TelegramApp>) -> Div {
    div()
        .px(px(6.))
        .py(px(4.))
        .rounded(px(20.))
        .bg(NightPalette::surface())
        .border_1()
        .border_color(NightPalette::popover_border())
        .shadow_lg()
        .occlude()
        .flex()
        .gap(px(2.))
        .children(
            reactions
                .into_iter()
                .enumerate()
                .map(|(i, (emoji, action))| {
                    div()
                        .id(("qreact", i))
                        .size(px(30.))
                        .rounded_full()
                        .hover(|s| s.bg(NightPalette::surface_elevated()))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        // Pressing outside the menu closes it before a click would count
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, _, cx| this.dispatch(action.clone(), cx)),
                        )
                        .child(emoji)
                }),
        )
}
