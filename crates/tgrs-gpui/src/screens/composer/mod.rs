//! The composer, its reply/edit banner, the inline bot panel and the emoji/sticker/GIF
//! picker, drawn from the session's
//! [`ComposerVm`](tgrs_app::session::view_model::composer::ComposerVm).

use gpui::{AnyElement, Context, Div, ObjectFit, Window, div, img, prelude::*, px};
use gpui_component::{
    input::{IndentInline, MoveDown, MoveUp, Paste},
    scroll::ScrollableElement,
};
#[cfg(feature = "bot-keyboards")]
use tgrs_app::theme::chat::BotButtons;
use tgrs_app::{
    session::{
        Action, Input,
        composer::PickerTab,
        view_model::composer::{InlinePanelVm, PickerVm},
    },
    theme::panels::Panel,
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{
        button::{chip, icon_button, tab},
        text_box::composer,
    },
    molecules::strip::{self, strip_button},
    tokens::{NightPalette, Size},
};

#[cfg(feature = "bot-keyboards")]
use super::bot_buttons;
use super::chat_bar;
use crate::app::TelegramApp;

impl TelegramApp {
    pub(crate) fn render_composer(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Div {
        let vm = self.session.composer_vm();
        self.set_placeholder(Input::Composer, vm.placeholder, window, cx);

        let autocomplete_panel = vm.autocomplete.map(|ac| {
            let mut list = div()
                .px(px(12.))
                .py(px(4.))
                .bg(NightPalette::surface_elevated())
                .border_t_1()
                .border_color(NightPalette::border())
                .flex()
                .flex_col()
                .gap(px(2.));
            for item in ac.items {
                let idx = item.index;
                list = list.child(
                    div()
                        .id(("ac-item", idx))
                        .px(px(8.))
                        .py(px(4.))
                        .rounded(Size::radius())
                        .flex()
                        .items_center()
                        .gap(px(8.))
                        .cursor_pointer()
                        .when(item.selected, |d| d.bg(NightPalette::surface_selected()))
                        .hover(|s| s.bg(NightPalette::surface_hover()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.dispatch(Action::AcceptAutocomplete(Some(idx)), cx);
                        }))
                        .child(
                            div()
                                .text_size(Size::small())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(NightPalette::text_primary())
                                .child(item.label),
                        )
                        .when(!item.detail.is_empty(), |row| {
                            row.child(
                                div()
                                    .text_size(Size::small())
                                    .text_color(NightPalette::text_secondary())
                                    .child(item.detail),
                            )
                        }),
                );
            }
            list
        });

        let link_preview_bar = vm.link_preview.map(|lp| {
            div()
                .px(px(14.))
                .py(px(4.))
                .bg(NightPalette::surface())
                .border_t_1()
                .border_color(NightPalette::border())
                .flex()
                .items_center()
                .gap(px(6.))
                .child(
                    div()
                        .text_size(Size::small())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(NightPalette::accent_text())
                        .child(lp.label),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .overflow_hidden()
                        .whitespace_nowrap()
                        .text_size(Size::small())
                        .text_color(NightPalette::text_secondary())
                        .child(lp.url),
                )
                .child(
                    chip("lp-disable", lp.disable_label, lp.is_disabled, cx).on_click(cx.listener(
                        |this, _, _, cx| this.dispatch(Action::ToggleLinkPreviewDisabled, cx),
                    )),
                )
                .child(
                    chip("lp-above", lp.above_label, lp.show_above_text, cx).on_click(cx.listener(
                        |this, _, _, cx| this.dispatch(Action::ToggleLinkPreviewAbove, cx),
                    )),
                )
                .child(
                    chip("lp-small", lp.small_label, lp.prefer_small_media, cx).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.dispatch(Action::ToggleLinkPreviewSmall, cx)
                        }),
                    ),
                )
        });

        let inline_panel = vm.inline.map(|p| self.render_inline_panel(p, cx));

        let banner = vm.banner.map(|b| {
            let mark = if b.editing {
                Icon::EditFilled
            } else {
                Icon::ReplyFilled
            };
            let size = Size::strip_button();
            let close = strip_button("cancel-reply-edit", Icon::Close.path(), size, cx);
            let close = close
                .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::CancelReplyEdit, cx)));
            strip::banner(mark.path(), b.title, b.snippet, close)
        });

        let (left, right) = self.buttons(Panel::Composer, cx);
        #[cfg(feature = "bot-keyboards")]
        let bot_start_bar = vm.show_bot_start.then(|| {
            div()
                .id("bot-start-cta")
                .px(px(14.))
                .py(px(6.))
                .bg(NightPalette::surface())
                .cursor_pointer()
                .hover(|s| s.bg(NightPalette::surface_hover()))
                .text_size(Size::small())
                .text_color(NightPalette::accent_text())
                .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::BotStart, cx)))
                .child(tgrs_i18n::t!("composer-bot-start"))
        });
        #[cfg(feature = "bot-keyboards")]
        let below = self.settings.theme.chat.bot_buttons == BotButtons::Wide;
        #[cfg(feature = "bot-keyboards")]
        let answers = vm.reply_keyboard.as_ref().filter(|_| below);
        #[cfg(feature = "bot-keyboards")]
        let answers = answers.map(|rows| bot_buttons::answers(rows, cx));
        #[cfg(feature = "bot-keyboards")]
        let reply_kb_panel = vm.reply_keyboard.filter(|_| !below).map(|rows| {
            div()
                .flex()
                .flex_col()
                .gap(px(4.))
                .px(px(12.))
                .py(px(6.))
                .bg(NightPalette::surface())
                .children(rows.into_iter().enumerate().map(|(r_idx, row_btns)| {
                    div()
                        .flex()
                        .gap(px(4.))
                        .children(row_btns.into_iter().enumerate().map(|(c_idx, label)| {
                            let send_text = label.clone();
                            div()
                                .id(gpui::ElementId::Name(
                                    format!("reply-kb-{r_idx}-{c_idx}").into(),
                                ))
                                .flex_1()
                                .px(px(8.))
                                .py(px(6.))
                                .rounded(px(6.))
                                .bg(NightPalette::surface_elevated())
                                .hover(|s| s.bg(NightPalette::surface_hover()))
                                .cursor_pointer()
                                .text_size(Size::small())
                                .text_color(NightPalette::text_primary())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.dispatch(
                                        Action::SendReplyKeyboardButton(send_text.clone()),
                                        cx,
                                    );
                                }))
                                .child(label)
                        }))
                }))
        });
        let place = self.settings.theme.panels.get(Panel::Composer);
        let (side, size) = (place.side, place.size);
        let wrapper = div()
            .flex()
            .flex_col()
            .children(autocomplete_panel)
            .children(link_preview_bar)
            .children(inline_panel);
        #[cfg(feature = "bot-keyboards")]
        let wrapper = wrapper.children(bot_start_bar).children(reply_kb_panel);
        // As high as the theme says, until the text needs more; the buttons stay in the last
        // row
        let space = (px(size) - Size::composer_y() * 2.0).max(px(0.0));
        let row_of = |buttons: Vec<AnyElement>| {
            div()
                .min_h(space)
                .flex_shrink_0()
                .flex()
                .items_center()
                .gap(Size::composer_gap())
                .children(buttons)
        };
        let wrapper = wrapper.children(banner).child(
            chat_bar(div(), side)
                .px(Size::composer_x())
                .py(Size::composer_y())
                .flex()
                .items_end()
                .gap(Size::composer_gap())
                .child(row_of(left))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .min_h(space)
                        .flex()
                        .flex_col()
                        .justify_center()
                        .capture_action(cx.listener(|this, _: &MoveUp, _, cx| {
                            if this.session.composer_autocomplete().is_some() {
                                cx.stop_propagation();
                                this.dispatch(Action::StepAutocomplete(-1), cx);
                            } else if this.session.composer.text.is_empty() {
                                cx.stop_propagation();
                                this.dispatch(Action::EditLastOwn, cx);
                            }
                        }))
                        .capture_action(cx.listener(|this, _: &MoveDown, _, cx| {
                            if this.session.composer_autocomplete().is_some() {
                                cx.stop_propagation();
                                this.dispatch(Action::StepAutocomplete(1), cx);
                            }
                        }))
                        .capture_action(cx.listener(|this, _: &IndentInline, _, cx| {
                            if this.session.composer_autocomplete().is_some() {
                                cx.stop_propagation();
                                this.dispatch(Action::AcceptAutocomplete(None), cx);
                            }
                        }))
                        .capture_action(cx.listener(|this, _: &Paste, _, cx| {
                            this.dispatch(Action::PasteIfNoText, cx);
                        }))
                        .on_action(cx.listener(Self::format_composer))
                        .child(composer(&self.inputs.composer)),
                )
                .child(row_of(right)),
        );
        #[cfg(feature = "bot-keyboards")]
        let wrapper = wrapper.children(answers);
        wrapper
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
                    .rounded(Size::radius())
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
                                    .text_size(Size::small())
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .text_color(NightPalette::accent_text())
                                    .child(r.label),
                            )
                            .child(
                                div()
                                    .text_size(Size::small())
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
                            .text_size(Size::body())
                            .text_color(NightPalette::text_primary())
                            .child(format!("[{}] {}", r.label, r.title)),
                    )
                    .when(!r.description.is_empty(), |el| {
                        el.child(
                            div()
                                .text_size(Size::small())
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
                                    .text_size(Size::small())
                                    .text_color(NightPalette::accent_text())
                                    .child(p.badge),
                            )
                            .child(
                                div()
                                    .text_size(Size::small())
                                    .text_color(NightPalette::text_primary())
                                    .child(p.title),
                            )
                            .when_some(p.notice, |d, notice| {
                                d.child(
                                    div()
                                        .text_size(Size::small())
                                        .text_color(NightPalette::text_secondary())
                                        .child(notice),
                                )
                            }),
                    )
                    .child(
                        icon_button("inline-close", Icon::Close.path(), false, cx).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.dispatch(Action::CloseInlineResults, cx)
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .id("inline-results-scroll")
                    .max_h(px(if grid { 232. } else { 180. }))
                    .overflow_y_scrollbar()
                    .p(px(6.))
                    .flex()
                    .flex_col()
                    .gap(px(4.))
                    .when_some(p.error, |d, err| {
                        d.child(
                            div()
                                .px(px(8.))
                                .py(px(4.))
                                .text_size(Size::small())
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

    pub(super) fn render_picker(&mut self, p: PickerVm, cx: &mut Context<Self>) -> Div {
        let tabs = p.tabs.into_iter().enumerate().map(|(at, t)| {
            let kind = t.tab;
            tab(("picker-tab", at), t.label, t.active, cx).on_click(cx.listener(
                move |this, _, _, cx| {
                    this.dispatch(Action::SetPickerTab(kind), cx);
                },
            ))
        });
        let tabs = div()
            .flex()
            .px(px(6.))
            .border_b_1()
            .border_color(NightPalette::border())
            .children(tabs);

        let body = match p.tab {
            PickerTab::Emoji => div()
                .id("emoji-grid")
                .flex_1()
                .overflow_y_scrollbar()
                .p(px(10.))
                .flex()
                .flex_wrap()
                .content_start()
                .gap(px(6.))
                .children(p.emojis.iter().enumerate().map(|(i, &em)| {
                    div()
                        .id(("em", i))
                        .size(px(38.))
                        .rounded(Size::radius())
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
                        .text_size(Size::small())
                        .text_color(NightPalette::text_secondary())
                        .child(p.gif_hint),
                )
                .child(
                    div().flex().flex_wrap().gap(px(6.)).children(
                        p.gif_topics
                            .into_iter()
                            .enumerate()
                            .map(|(i, (topic, label))| {
                                chip(("gif-q", i), label, false, cx).on_click(cx.listener(
                                    move |this, _, _, cx| {
                                        this.dispatch(Action::StartGifQuery(topic.to_owned()), cx);
                                    },
                                ))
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
                            chip(("sset", sid as usize), s.title, s.active, cx).on_click(
                                cx.listener(move |this, _, _, cx| {
                                    this.dispatch(Action::OpenStickerSet(sid), cx);
                                }),
                            )
                        })),
                )
                .child(
                    div()
                        .id("sticker-grid")
                        .flex_1()
                        .overflow_y_scrollbar()
                        .p(px(8.))
                        .flex()
                        .flex_wrap()
                        .content_start()
                        .gap(px(6.))
                        .children(p.stickers.into_iter().enumerate().map(|(idx, st)| {
                            let has_img = st.image.is_some();
                            let sticker = st.sticker.clone();
                            div()
                                .id(gpui::ElementId::Name(
                                    format!("st-{}-{idx}", st.sticker.file_id).into(),
                                ))
                                .size(px(68.))
                                .rounded(Size::radius())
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

        div()
            .w(px(336.))
            .h(px(360.))
            .flex()
            .flex_col()
            .child(tabs)
            .child(body)
    }
}
