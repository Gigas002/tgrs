//! The composer, its reply/edit banner, the inline bot panel and the emoji/sticker/GIF
//! picker, drawn from the session's
//! [`ComposerVm`](tgrs_app::session::view_model::composer::ComposerVm).

use gpui::{Anchor, Context, Div, ObjectFit, anchored, deferred, div, img, prelude::*, px, svg};
use tgrs_app::session::{
    Action,
    composer::PickerTab,
    view_model::composer::{InlinePanelVm, PickerVm},
};
use tgrs_gpui_ui::tokens::NightPalette;

use crate::app::{TelegramApp, helpers::*};

impl TelegramApp {
    pub(crate) fn render_composer(&mut self, cx: &mut Context<Self>) -> Div {
        let vm = self.session.composer_vm();
        self.inputs
            .composer
            .update(cx, |i, cx| i.set_placeholder(vm.placeholder, cx));

        let inline_panel = vm.inline.map(|p| self.render_inline_panel(p, cx));

        let banner = vm.banner.map(|b| {
            div()
                .px(px(14.))
                .py(px(6.))
                .bg(NightPalette::surface())
                .border_t_1()
                .border_color(NightPalette::border())
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_xs()
                        .text_color(NightPalette::accent_text())
                        .child(b.text),
                )
                .child(icon_btn(
                    "cancel-reply-edit",
                    "icons/close.svg",
                    false,
                    cx.listener(|this, _, _, cx| this.dispatch(Action::CancelReplyEdit, cx)),
                ))
        });

        let picker_open = vm.picker.is_some();
        let sticker_btn = div()
            .relative()
            .child(icon_btn(
                "btn-stickers",
                "icons/emoji.svg",
                picker_open,
                cx.listener(|this, _, _, cx| this.dispatch(Action::TogglePicker, cx)),
            ))
            .when_some(vm.picker, |anchor_el, p| {
                anchor_el.child(self.render_picker(p, cx))
            });

        let silent = vm.silent;
        div()
            .flex()
            .flex_col()
            .children(inline_panel)
            .children(banner)
            .child(
                div()
                    .px(px(10.))
                    .py(px(8.))
                    .bg(NightPalette::surface())
                    .border_t_1()
                    .border_color(NightPalette::border())
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .child(icon_btn(
                        "btn-attach",
                        "icons/attach.svg",
                        false,
                        cx.listener(|this, _, _, cx| this.dispatch(Action::PickFiles, cx)),
                    ))
                    .child(icon_btn(
                        "btn-paste",
                        "icons/paste.svg",
                        false,
                        cx.listener(|this, _, _, cx| this.dispatch(Action::PasteAttachment, cx)),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .px(px(8.))
                            .py(px(6.))
                            .text_sm()
                            .child(self.inputs.composer.clone()),
                    )
                    .child(sticker_btn)
                    .child(icon_btn(
                        "btn-silent",
                        if silent {
                            "icons/bell_off.svg"
                        } else {
                            "icons/bell.svg"
                        },
                        silent,
                        cx.listener(|this, _, _, cx| this.dispatch(Action::ToggleSilent, cx)),
                    ))
                    .child(
                        div()
                            .id("btn-send")
                            .size(px(34.))
                            .rounded_full()
                            .hover(|s| s.bg(NightPalette::surface_elevated()))
                            .cursor_pointer()
                            .flex()
                            .items_center()
                            .justify_center()
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dispatch(Action::SendComposer, cx);
                            }))
                            .child(
                                svg()
                                    .path("icons/send.svg")
                                    .size(px(20.))
                                    .text_color(NightPalette::accent_text()),
                            ),
                    ),
            )
    }

    fn render_inline_panel(&mut self, p: InlinePanelVm, cx: &mut Context<Self>) -> Div {
        let grid = p.grid;
        let tiles = p.results.into_iter().map(|r| {
            let index = r.index;
            let send = cx.listener(move |this, _, _, cx| {
                this.dispatch(Action::SendInlineResult(index), cx);
            });
            if grid {
                let has_img = r.image.is_some();
                div()
                    .id(("inline-tile", index))
                    .size(px(104.))
                    .rounded(px(8.))
                    .overflow_hidden()
                    .bg(NightPalette::surface_elevated())
                    .border_1()
                    .border_color(NightPalette::border())
                    .hover(|s| s.border_color(NightPalette::accent()))
                    .cursor_pointer()
                    .flex()
                    .items_center()
                    .justify_center()
                    .on_click(send)
                    .when_some(r.image, |tile, path| {
                        tile.child(img(path).size(px(104.)).object_fit(ObjectFit::Cover))
                    })
                    .when(!has_img, |tile| {
                        tile.p(px(6.))
                            .flex_col()
                            .gap(px(2.))
                            .child(
                                div()
                                    .text_xs()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(NightPalette::accent_text())
                                    .child(r.label),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_color(NightPalette::text_secondary())
                                    .child(r.title),
                            )
                    })
            } else {
                div()
                    .id(("inline-res", index))
                    .px(px(12.))
                    .py(px(7.))
                    .rounded(px(6.))
                    .hover(|s| s.bg(NightPalette::surface_hover()))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .on_click(send)
                    .child(
                        div()
                            .text_sm()
                            .text_color(NightPalette::text_primary())
                            .child(format!("[{}] {}", r.label, r.title)),
                    )
                    .when(!r.description.is_empty(), |el| {
                        el.child(
                            div()
                                .text_xs()
                                .text_color(NightPalette::text_secondary())
                                .child(r.description),
                        )
                    })
            }
        });
        let results: Vec<_> = tiles.collect();

        div()
            .bg(NightPalette::surface())
            .border_t_1()
            .border_color(NightPalette::border())
            .flex()
            .flex_col()
            .child(
                div()
                    .px(px(12.))
                    .py(px(6.))
                    .border_b_1()
                    .border_color(NightPalette::border())
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .child(
                                div()
                                    .px(px(6.))
                                    .py(px(2.))
                                    .rounded(px(6.))
                                    .bg(NightPalette::surface_elevated())
                                    .text_xs()
                                    .text_color(NightPalette::accent_text())
                                    .child(p.badge),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(NightPalette::text_primary())
                                    .child(p.title),
                            )
                            .when_some(p.loading, |d, loading| {
                                d.child(
                                    div()
                                        .text_xs()
                                        .text_color(NightPalette::text_secondary())
                                        .child(loading),
                                )
                            }),
                    )
                    .child(icon_btn(
                        "inline-close",
                        "icons/close.svg",
                        false,
                        cx.listener(|this, _, _, cx| this.dispatch(Action::CloseInlineResults, cx)),
                    )),
            )
            .child(
                div()
                    .id("inline-results-scroll")
                    .max_h(px(if grid { 232. } else { 180. }))
                    .overflow_y_scroll()
                    .p(px(6.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .when_some(p.error, |d, err| {
                        d.child(
                            div()
                                .px(px(8.))
                                .py(px(4.))
                                .text_xs()
                                .text_color(NightPalette::danger())
                                .child(err),
                        )
                    })
                    .map(|d| {
                        if grid {
                            d.child(div().flex().flex_wrap().gap(px(6.)).children(results))
                        } else {
                            d.children(results)
                        }
                    }),
            )
    }

    fn render_picker(&mut self, p: PickerVm, cx: &mut Context<Self>) -> impl IntoElement {
        let tabs_header = div()
            .px(px(10.))
            .pt(px(8.))
            .border_b_1()
            .border_color(NightPalette::border())
            .flex()
            .items_center()
            .justify_around()
            .children(p.tabs.into_iter().map(|t| {
                let tab = t.tab;
                let fg = if t.active {
                    NightPalette::accent_text()
                } else {
                    NightPalette::text_secondary()
                };
                div()
                    .id(("picker-tab", tab as usize))
                    .px(px(10.))
                    .pb(px(6.))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(4.))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch(Action::SetPickerTab(tab), cx);
                    }))
                    .child(
                        div()
                            .text_xs()
                            .font_weight(if t.active {
                                gpui::FontWeight::SEMIBOLD
                            } else {
                                gpui::FontWeight::MEDIUM
                            })
                            .text_color(fg)
                            .child(t.label),
                    )
                    .child(div().w(px(48.)).h(px(2.)).rounded(px(1.)).bg(if t.active {
                        NightPalette::accent_text()
                    } else {
                        gpui::rgba(0x00000000)
                    }))
            }));

        let body = match p.tab {
            PickerTab::Emoji => div()
                .id("emoji-grid")
                .flex_1()
                .overflow_y_scroll()
                .p(px(10.))
                .flex()
                .flex_wrap()
                .gap(px(6.))
                .children(p.emojis.iter().enumerate().map(|(i, &em)| {
                    div()
                        .id(("em", i))
                        .size(px(38.))
                        .rounded(px(8.))
                        .hover(|s| s.bg(NightPalette::surface_hover()))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_xl()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.dispatch(Action::InsertText(em.to_owned()), cx);
                        }))
                        .child(em)
                }))
                .into_any_element(),
            PickerTab::Gifs => div()
                .p(px(12.))
                .flex()
                .flex_col()
                .gap(px(8.))
                .child(
                    div()
                        .text_xs()
                        .text_color(NightPalette::text_secondary())
                        .child(p.gif_hint),
                )
                .child(
                    div().flex().flex_wrap().gap(px(6.)).children(
                        p.gif_topics
                            .into_iter()
                            .enumerate()
                            .map(|(i, (topic, label))| {
                                div()
                                    .id(("gif-q", i))
                                    .px(px(10.))
                                    .py(px(6.))
                                    .rounded(px(8.))
                                    .bg(NightPalette::surface_elevated())
                                    .hover(|s| s.bg(NightPalette::surface_hover()))
                                    .cursor_pointer()
                                    .text_xs()
                                    .text_color(NightPalette::text_primary())
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.dispatch(Action::StartGifQuery(topic.to_owned()), cx);
                                    }))
                                    .child(label)
                            }),
                    ),
                )
                .into_any_element(),
            PickerTab::Stickers => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(
                    div()
                        .id("sticker-sets-bar")
                        .px(px(8.))
                        .py(px(6.))
                        .border_b_1()
                        .border_color(NightPalette::border())
                        .flex()
                        .gap(px(4.))
                        .overflow_x_scroll()
                        .children(p.sets.into_iter().map(|s| {
                            let sid = s.id;
                            div()
                                .id(("sset", sid as usize))
                                .px(px(8.))
                                .py(px(3.))
                                .rounded(px(6.))
                                .bg(if s.active {
                                    NightPalette::surface_elevated()
                                } else {
                                    NightPalette::surface()
                                })
                                .hover(|st| st.bg(NightPalette::surface_hover()))
                                .text_xs()
                                .text_color(if s.active {
                                    NightPalette::accent_text()
                                } else {
                                    NightPalette::text_secondary()
                                })
                                .cursor_pointer()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.dispatch(Action::OpenStickerSet(sid), cx);
                                }))
                                .child(s.title)
                        })),
                )
                .child(
                    div()
                        .id("sticker-grid")
                        .flex_1()
                        .overflow_y_scroll()
                        .p(px(8.))
                        .flex()
                        .flex_wrap()
                        .gap(px(6.))
                        .children(p.stickers.into_iter().map(|st| {
                            let has_img = st.image.is_some();
                            let sticker = st.sticker.clone();
                            div()
                                .id(("st", st.sticker.file_id as usize))
                                .size(px(68.))
                                .rounded(px(8.))
                                .hover(|s| s.bg(NightPalette::surface_hover()))
                                .cursor_pointer()
                                .flex()
                                .items_center()
                                .justify_center()
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.dispatch(Action::SendSticker(sticker.clone()), cx);
                                }))
                                .when_some(st.image, |cell, path| {
                                    cell.child(
                                        img(path).size(px(60.)).object_fit(ObjectFit::Contain),
                                    )
                                })
                                .when(!has_img, |cell| cell.text_2xl().child(st.emoji))
                        })),
                )
                .into_any_element(),
        };

        deferred(
            anchored()
                .anchor(Anchor::BottomRight)
                .snap_to_window_with_margin(px(8.))
                .child(
                    div()
                        .w(px(336.))
                        .h(px(360.))
                        .mb(px(8.))
                        .rounded(px(12.))
                        .bg(NightPalette::surface())
                        .border_1()
                        .border_color(NightPalette::popover_border())
                        .shadow_lg()
                        .flex()
                        .flex_col()
                        .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                            if this.session.composer.picker.open {
                                this.dispatch(Action::TogglePicker, cx);
                            }
                        }))
                        .child(tabs_header)
                        .child(body),
                ),
        )
        .priority(2)
    }
}
