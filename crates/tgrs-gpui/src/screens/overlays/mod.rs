//! The right-hand drawer: whatever overlay is open, drawn from the session's generic
//! [`DrawerVm`](tgrs_app::session::view_model::drawer::DrawerVm).

use gpui::{
    AnyElement, Context, Div, MouseButton, ObjectFit, SharedString, Window, deferred, div, img,
    prelude::*, px,
};
use gpui_component::{button::Button, scroll::ScrollableElement};
use tgrs_app::session::{
    Action, Input,
    view_model::drawer::{DrawerRow, DrawerTab, ProfileHeaderVm},
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{
        avatar::avatar_circle,
        button::{ButtonKind, chip, icon_button, text_button},
        text_box::text_box,
    },
    molecules::row::two_line_row,
    tokens::{Lettered, NightPalette, Size, Typeface},
};

use crate::app::TelegramApp;

fn secondary(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(Size::small())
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
        let main = two_line_row(
            ("drawer-row", idx),
            row.icon.map(Icon::path),
            row.title,
            row.subtitle,
            action.is_some(),
        )
        .on_click(cx.listener(move |this, _, _, cx| {
            if let Some(a) = action.clone() {
                this.dispatch(a, cx);
            }
        }));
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

    fn chip(&self, id: (&'static str, usize), tab: DrawerTab, cx: &mut Context<Self>) -> Button {
        let action = tab.action;
        chip(id, tab.label, tab.active, cx)
            .on_click(cx.listener(move |this, _, _, cx| this.dispatch(action.clone(), cx)))
    }

    fn profile_header(&self, p: ProfileHeaderVm, cx: &mut Context<Self>) -> Div {
        let avatar = match p.avatar {
            Some(path) => div()
                .size(px(72.))
                .rounded_full()
                .overflow_hidden()
                .child(img(path).size(px(72.)).object_fit(ObjectFit::Cover)),
            None => avatar_circle(p.initials, NightPalette::peer(p.chat_id), px(72.0), false),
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
                    .text_size(Size::heading())
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_color(NightPalette::text_primary())
                    .child(p.name),
            )
            .when(!p.status.is_empty(), |d| d.child(secondary(p.status)))
            .children(p.fields.into_iter().map(|(label, value)| {
                div().w_full().child(secondary(label)).child(
                    div()
                        .text_size(Size::small())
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

    /// What is open beside the chat, in `place`.
    pub(crate) fn render_overlay_drawer(
        &mut self,
        place: Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let d = self.session.drawer_vm()?;
        if let Some(input) = &d.input {
            self.set_placeholder(Input::Overlay, input.placeholder, window, cx);
        }

        let mut body = div().flex().flex_col().gap(Size::xs());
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
            let mono = d.monospace_lines;
            body = body.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(px(if mono { 0. } else { 4. }))
                    .children(d.lines.into_iter().map(move |l| {
                        let row = div().text_color(NightPalette::text_secondary());
                        let row = if mono {
                            row.face(Typeface::code())
                        } else {
                            row.text_size(Size::small())
                        };
                        row.child(l)
                    })),
            );
        }
        if let Some(input) = d.input {
            body = body
                .child(text_box(&self.inputs.overlay))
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
                text_button("drawer-footer", footer.title, ButtonKind::Quiet, cx)
                    .mt(px(8.))
                    .w_full()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if let Some(a) = action.clone() {
                            this.dispatch(a, cx);
                        }
                    })),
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
                            .text_size(Size::small())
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
                                px(34.0),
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
                                            .text_size(Size::small())
                                            .font_weight(gpui::FontWeight::SEMIBOLD)
                                            .text_color(NightPalette::text_primary())
                                            .child(m.name),
                                    )
                                    .when(!m.status.is_empty(), |col| {
                                        col.child(
                                            div()
                                                .text_size(Size::small())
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
                                        .text_size(Size::small())
                                        .text_color(NightPalette::accent_text())
                                        .child(role),
                                )
                            })
                    })),
            );
        }

        let back = d.back;
        Some(
            place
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
                        .gap(px(6.))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(px(6.))
                                .min_w_0()
                                .flex_1()
                                .when_some(back, |row, back_action| {
                                    row.child(
                                        icon_button("drawer-back", Icon::Back.path(), false, cx)
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.dispatch(back_action.clone(), cx);
                                            })),
                                    )
                                })
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .min_w_0()
                                        .child(
                                            div()
                                                .face(Typeface::panel_title())
                                                .text_color(NightPalette::text_primary())
                                                .child(d.title),
                                        )
                                        .when(!d.subtitle.is_empty(), |c| {
                                            c.child(
                                                secondary(d.subtitle)
                                                    .face(Typeface::panel_subtitle()),
                                            )
                                        }),
                                ),
                        )
                        .child(
                            icon_button("drawer-close", Icon::Close.path(), false, cx).on_click(
                                cx.listener(|this, _, _, cx| {
                                    this.dispatch(Action::CloseOverlay, cx)
                                }),
                            ),
                        ),
                )
                .child(
                    div()
                        .id("drawer-scroll")
                        .flex_1()
                        .overflow_y_scrollbar()
                        .p(Size::md())
                        .child(body),
                ),
        )
    }

    /// Renders the active non-profile overlay in a centered dimmed modal layer when
    /// `[panels.info] mode = "modal"`.
    pub(crate) fn render_modal_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.session.modal_overlay(&self.settings.theme.panels) {
            return None;
        }
        let card = div()
            .w(px(440.))
            .h(px(540.))
            .max_h(px(560.))
            .rounded(px(12.))
            .bg(NightPalette::surface())
            .border_1()
            .border_color(NightPalette::popover_border())
            .shadow_lg()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let card = self.render_overlay_drawer(card, window, cx)?;
        let mut backdrop = NightPalette::bg();
        backdrop.a = 0.55;
        Some(
            deferred(
                div()
                    .id("modal-layer")
                    .absolute()
                    .inset_0()
                    .bg(backdrop)
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, cx| this.dispatch(Action::CloseOverlay, cx)),
                    )
                    .child(card),
            )
            .priority(2)
            .into_any_element(),
        )
    }
}
