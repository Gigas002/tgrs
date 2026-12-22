//! The right-hand drawer: whatever overlay is open, drawn from the session's generic
//! [`DrawerVm`](tgrs_app::session::view_model::drawer::DrawerVm).

use gpui::{Context, Div, ObjectFit, SharedString, div, img, prelude::*, px};
use tgrs_app::assets::Icon;
use tgrs_app::session::{
    Action,
    view_model::drawer::{DrawerRow, DrawerTab, ProfileHeaderVm},
};
use tgrs_gpui_ui::{atoms::avatar::avatar_circle, tokens::NightPalette};

use crate::app::{TelegramApp, helpers::*};

fn secondary(text: impl Into<SharedString>) -> Div {
    div()
        .text_xs()
        .text_color(NightPalette::text_secondary())
        .child(text.into())
}

impl TelegramApp {
    fn row(&self, idx: usize, row: DrawerRow, cx: &mut Context<Self>) -> gpui::AnyElement {
        let action = row.action;
        let sides: Vec<_> = row
            .sides
            .into_iter()
            .enumerate()
            .map(|(i, t)| self.chip(("drawer-row-side", idx * 8 + i), t, cx))
            .collect();
        let main = drawer_row(
            ("drawer-row", idx),
            row.icon,
            row.title,
            row.subtitle,
            action.is_some(),
            cx.listener(move |this, _, _, cx| {
                if let Some(a) = action.clone() {
                    this.dispatch(a, cx);
                }
            }),
        );
        match sides.len() {
            0 => main.into_any_element(),
            1 => div()
                .flex()
                .items_center()
                .gap(px(6.))
                .child(div().flex_1().min_w_0().child(main))
                .children(sides)
                .into_any_element(),
            // Several don't fit beside the row
            _ => div()
                .flex()
                .flex_col()
                .child(main)
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .px(px(10.))
                        .pb(px(6.))
                        .children(sides),
                )
                .into_any_element(),
        }
    }

    fn chip(
        &self,
        id: (&'static str, usize),
        tab: DrawerTab,
        cx: &mut Context<Self>,
    ) -> gpui::Stateful<Div> {
        let action = tab.action;
        div()
            .id(id)
            .px(px(10.))
            .py(px(4.))
            .rounded(px(12.))
            .bg(if tab.active {
                NightPalette::accent()
            } else {
                NightPalette::surface_elevated()
            })
            .hover(|s| s.bg(NightPalette::surface_hover()))
            .cursor_pointer()
            .text_xs()
            .text_color(NightPalette::text_primary())
            .on_click(cx.listener(move |this, _, _, cx| this.dispatch(action.clone(), cx)))
            .child(tab.label)
    }

    fn profile_header(&self, p: ProfileHeaderVm, cx: &mut Context<Self>) -> Div {
        let avatar = match p.avatar {
            Some(path) => div()
                .size(px(72.))
                .rounded_full()
                .overflow_hidden()
                .child(img(path).size(px(72.)).object_fit(ObjectFit::Cover)),
            None => avatar_circle(p.initials, NightPalette::peer(p.chat_id), 72.0, false),
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .gap(px(4.))
            .pb(px(8.))
            .child(avatar)
            .child(
                div()
                    .text_base()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(NightPalette::text_primary())
                    .child(p.name),
            )
            .when(!p.status.is_empty(), |d| d.child(secondary(p.status)))
            .children(p.fields.into_iter().map(|(label, value)| {
                div().w_full().child(secondary(label)).child(
                    div()
                        .text_xs()
                        .text_color(NightPalette::text_primary())
                        .child(value),
                )
            }))
            .child(
                div()
                    .pt(px(6.))
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .gap(px(6.))
                    .children(
                        p.buttons
                            .into_iter()
                            .enumerate()
                            .map(|(i, b)| self.chip(("profile-btn", i), b, cx)),
                    ),
            )
    }

    pub(crate) fn render_overlay_drawer(&mut self, cx: &mut Context<Self>) -> Option<Div> {
        let d = self.session.drawer_vm()?;
        if let Some(input) = &d.input {
            let placeholder = input.placeholder;
            self.inputs
                .overlay
                .update(cx, |i, cx| i.set_placeholder(placeholder, cx));
        }

        let mut body = div().flex().flex_col().gap(px(6.));
        if let Some(p) = d.profile {
            body = body.child(self.profile_header(p, cx));
        }
        if !d.tabs.is_empty() {
            body = body.child(
                div().flex().flex_wrap().gap(px(4.)).children(
                    d.tabs
                        .into_iter()
                        .enumerate()
                        .map(|(i, t)| self.chip(("drawer-tab", i), t, cx)),
                ),
            );
        }
        if !d.lines.is_empty() {
            body = body.child(div().flex().flex_col().gap(px(4.)).children(
                d.lines.into_iter().map(|l| {
                    div()
                        .text_xs()
                        .text_color(NightPalette::text_secondary())
                        .child(l)
                }),
            ));
        }
        if let Some(input) = d.input {
            body = body
                .child(
                    div()
                        .px(px(10.))
                        .py(px(7.))
                        .rounded(px(8.))
                        .bg(NightPalette::surface_elevated())
                        .text_sm()
                        .child(self.inputs.overlay.clone()),
                )
                .when(!input.hint.is_empty(), |b| b.child(secondary(input.hint)));
        }
        if let Some(notice) = d.notice {
            body = body.child(div().py(px(18.)).child(secondary(notice)));
        }
        body = body.children(
            d.bulk
                .into_iter()
                .chain(d.rows)
                .enumerate()
                .map(|(i, r)| self.row(i, r, cx))
                .collect::<Vec<_>>(),
        );
        if !d.grid.is_empty() {
            body = body.child(div().pt(px(8.)).flex().flex_wrap().gap(px(5.)).children(
                d.grid.into_iter().enumerate().map(|(i, t)| {
                    let action = t.action;
                    let has_img = t.image.is_some();
                    div()
                        .id(("sm-tile", i))
                        .size(px(90.))
                        .rounded(px(6.))
                        .overflow_hidden()
                        .bg(NightPalette::surface_elevated())
                        .border_1()
                        .border_color(NightPalette::border())
                        .hover(|s| s.border_color(NightPalette::accent()))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(a) = action.clone() {
                                this.dispatch(a, cx);
                            }
                        }))
                        .when_some(t.image, |tile, p| {
                            tile.child(img(p).size(px(90.)).object_fit(ObjectFit::Cover))
                        })
                        .when(!has_img, |tile| tile.child(secondary(t.label)))
                }),
            ));
        }
        if let Some(footer) = d.footer {
            let action = footer.action;
            body = body.child(
                div()
                    .id("drawer-footer")
                    .mt(px(8.))
                    .py(px(6.))
                    .rounded(px(6.))
                    .bg(NightPalette::surface_elevated())
                    .hover(|s| s.bg(NightPalette::surface_hover()))
                    .cursor_pointer()
                    .flex()
                    .justify_center()
                    .text_xs()
                    .text_color(NightPalette::accent_text())
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(a) = action.clone() {
                            this.dispatch(a, cx);
                        }
                    }))
                    .child(footer.title),
            );
        }
        if let Some((heading, members)) = d.members {
            body = body.child(
                div()
                    .mt(px(12.))
                    .pt(px(10.))
                    .border_t_1()
                    .border_color(NightPalette::border())
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(NightPalette::accent_text())
                            .child(heading),
                    )
                    .children(members.into_iter().map(|m| {
                        div()
                            .py(px(4.))
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(avatar_circle(
                                m.initials,
                                NightPalette::peer(m.user_id),
                                34.0,
                                m.online,
                            ))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .flex()
                                    .flex_col()
                                    .child(
                                        div()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .text_xs()
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(NightPalette::text_primary())
                                            .child(m.name),
                                    )
                                    .when(!m.status.is_empty(), |col| {
                                        col.child(
                                            div()
                                                .text_xs()
                                                .text_color(if m.online {
                                                    NightPalette::accent_text()
                                                } else {
                                                    NightPalette::text_secondary()
                                                })
                                                .child(m.status),
                                        )
                                    }),
                            )
                            .when_some(m.role, |row, role| {
                                row.child(
                                    div()
                                        .text_xs()
                                        .text_color(NightPalette::accent_text())
                                        .child(role),
                                )
                            })
                    })),
            );
        }

        Some(
            div()
                .w(px(340.))
                .flex_shrink_0()
                .h_full()
                .bg(NightPalette::surface())
                .border_l_1()
                .border_color(NightPalette::border())
                .flex()
                .flex_col()
                .child(
                    div()
                        .h(px(56.))
                        .px(px(14.))
                        .border_b_1()
                        .border_color(NightPalette::border())
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(NightPalette::text_primary())
                                        .child(d.title),
                                )
                                .when(!d.subtitle.is_empty(), |c| c.child(secondary(d.subtitle))),
                        )
                        .child(icon_btn(
                            "drawer-close",
                            Icon::Close,
                            false,
                            cx.listener(|this, _, _, cx| this.dispatch(Action::CloseOverlay, cx)),
                        )),
                )
                .child(
                    div()
                        .id("drawer-scroll")
                        .flex_1()
                        .overflow_y_scroll()
                        .p(px(12.))
                        .child(body),
                ),
        )
    }
}
