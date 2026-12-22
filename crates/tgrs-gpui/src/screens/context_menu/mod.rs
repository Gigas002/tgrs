//! The cursor-anchored menu of a chat or a message, drawn from the session's
//! [`MenuVm`](tgrs_app::session::view_model::menu::MenuVm).

use gpui::{Context, anchored, deferred, div, prelude::*, px};
use tgrs_app::session::Action;
use tgrs_gpui_ui::tokens::NightPalette;

use crate::app::{TelegramApp, helpers::*};

impl TelegramApp {
    pub(crate) fn render_context_menu(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let position = self.menu_position?;
        let selected = self.selected_text_in_menu_message();
        let vm = self.session.menu_vm(selected.as_deref())?;

        let reactions = (!vm.reactions.is_empty()).then(|| {
            div()
                .px(px(8.))
                .py(px(5.))
                .border_b_1()
                .border_color(NightPalette::border())
                .flex()
                .items_center()
                .justify_between()
                .children(
                    vm.reactions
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
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.dispatch(action.clone(), cx);
                                }))
                                .child(emoji)
                        }),
                )
        });

        let body = div()
            .w(px(210.))
            .py(px(4.))
            .rounded(px(10.))
            .bg(NightPalette::surface())
            .border_1()
            .border_color(NightPalette::popover_border())
            .shadow_lg()
            .flex()
            .flex_col()
            .children(reactions)
            .children(vm.items.into_iter().enumerate().map(|(i, item)| {
                let action = item.action;
                ctx_item(
                    ("ctx-item", i),
                    item.label,
                    item.danger,
                    cx.listener(move |this, _, _, cx| {
                        this.text_selection = None;
                        this.dispatch(action.clone(), cx);
                    }),
                )
            }));

        Some(
            deferred(
                anchored()
                    .position(position)
                    .snap_to_window_with_margin(px(8.))
                    .child(body.on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.dispatch(Action::CloseMenu, cx);
                    }))),
            )
            .priority(3)
            .into_any_element(),
        )
    }
}
