//! The composer, its reply/edit banner, the inline bot panel and the emoji/sticker/GIF
//! picker, drawn from the session's
//! [`ComposerVm`](tgrs_app::session::view_model::composer::ComposerVm).

use std::ops::Range;

use gpui::{
    AnyElement, Context, Div, ListSizingBehavior, ObjectFit, UniformList, Window, div, img,
    prelude::*, px, uniform_list,
};
use gpui_component::{
    input::{IndentInline, MoveDown, MoveUp, Paste},
    scroll::ScrollableElement,
};
#[cfg(feature = "bot-keyboards")]
use tgrs_app::theme::chat::BotButtons;
use tgrs_app::{
    player::Spot,
    session::{
        Action, Input,
        composer::PickerTab,
        view_model::composer::{InlinePanelVm, InlineResultVm, PickerVm, StickerVm},
    },
    theme::panels::{Panel, Side},
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{
        button::{chip, icon_button, tab},
        ripple::ripple,
        text_box::composer,
    },
    molecules::strip::{self, strip_button},
    tokens::{NightPalette, Size},
};

#[cfg(feature = "bot-keyboards")]
use super::bot_buttons;
use super::chat_bar;
use crate::app::{TelegramApp, run};

/// Width of the picker.
const PICKER_WIDTH: f32 = 336.0;
/// Side of a sticker's tile in it.
const STICKER: f32 = 68.0;
/// Side of the tile of a bot's result.
const INLINE_TILE: f32 = 104.0;

/// So many tiles with this side and this gap between them, in as many columns as there is space
/// for. Only the rows in view are drawn: what moves in the others would be played for nobody.
fn tiles(
    id: &'static str,
    count: usize,
    (width, side, gap): (f32, f32, f32),
    tile: impl Fn(&mut TelegramApp, usize, &mut Context<TelegramApp>) -> AnyElement + 'static,
    cx: &mut Context<TelegramApp>,
) -> UniformList {
    let columns = (((width + gap) / (side + gap)) as usize).max(1);
    let rows = cx.processor(move |this, rows: Range<usize>, _, cx| {
        let row = |row: usize| {
            let first = row * columns;
            let those = first..(first + columns).min(count);
            let those: Vec<_> = those.map(|at| tile(this, at, cx)).collect();
            div().flex().gap(px(gap)).pb(px(gap)).children(those)
        };
        rows.map(row).collect()
    });
    uniform_list(id, count.div_ceil(columns), rows)
}

impl TelegramApp {
    /// The composer in a chat `width` wide.
    pub(crate) fn render_composer(
        &mut self,
        width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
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

        let inline_panel = vm.inline.map(|p| self.render_inline_panel(p, width, cx));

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
                .children(ripple(NightPalette::ripple(), px(0.0)))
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
        let [left_corner, right_corner] = match side {
            Side::Bottom => self.corners,
            _ => [px(0.0); 2],
        };
        let wrapper = wrapper.children(banner).child(
            chat_bar(div(), side)
                .rounded_bl(left_corner)
                .rounded_br(right_corner)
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

    /// The result of a bot, as a tile.
    fn inline_tile(&self, result: &InlineResultVm, cx: &mut Context<Self>) -> AnyElement {
        /// How many times wider than high a GIF may be to be sharp, for nothing tells of that.
        const WIDEST: f32 = 2.0;

        let index = result.index;
        let still = result.image.clone().map(Into::into);
        let moving = result.moving.as_deref();
        let large = (INLINE_TILE * WIDEST, INLINE_TILE * WIDEST);
        let picture = self.moving(still, moving, (0, 0), large, false, Spot::Panel);
        let picture = picture.map(img);
        let tile = div()
            .id(("inline-tile", index))
            .size(px(INLINE_TILE))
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
            .on_click(run(Action::SendInlineResult(index), cx));
        if let Some(picture) = picture {
            let picture = picture.size(px(INLINE_TILE)).object_fit(ObjectFit::Cover);
            return tile.child(picture).into_any_element();
        }
        let kind = div()
            .text_size(Size::small())
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(NightPalette::accent_text())
            .child(result.label.clone());
        let title = div()
            .text_size(Size::small())
            .overflow_hidden()
            .whitespace_nowrap()
            .text_color(NightPalette::text_secondary())
            .child(result.title.clone());
        let words = tile.p(px(6.)).flex_col().gap(px(2.));
        words.child(kind).child(title).into_any_element()
    }

    fn render_inline_panel(&mut self, p: InlinePanelVm, width: f32, cx: &mut Context<Self>) -> Div {
        /// Between the results and the edges of the chat.
        const PADDING: f32 = 6.0;

        let results = p.results;
        let height = px(if p.grid { 232. } else { 180. });
        let shown = if p.grid {
            let count = results.len();
            let space = (width - PADDING * 2.0, INLINE_TILE, 6.0);
            let tile = move |this: &mut Self, at: usize, cx: &mut Context<Self>| {
                this.inline_tile(&results[at], cx)
            };
            let tiles = tiles("inline-tiles", count, space, tile, cx)
                .with_sizing_behavior(ListSizingBehavior::Infer)
                .max_h(height)
                .track_scroll(&self.inline_scroll);
            let tiles = div().relative().child(tiles);
            let tiles = tiles.vertical_scrollbar(&self.inline_scroll);
            tiles.into_any_element()
        } else {
            let results = results.into_iter().map(|r| {
                let send = run(Action::SendInlineResult(r.index), cx);
                let radius = px(6.0);
                div()
                    .id(("inline-res", r.index))
                    .px(px(12.))
                    .py(px(7.))
                    .rounded(radius)
                    .hover(|s| s.bg(NightPalette::surface_hover()))
                    .cursor_pointer()
                    .flex()
                    .flex_col()
                    .on_click(send)
                    .children(ripple(NightPalette::ripple(), radius))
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
            });
            let list = div().id("inline-results-scroll").max_h(height);
            let list = list.overflow_y_scrollbar().flex().flex_col().gap(px(4.));
            list.children(results).into_any_element()
        };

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
                    .p(px(PADDING))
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
                    .child(shown),
            )
    }

    /// The sticker `at` this place of those to choose from.
    fn sticker(&self, sticker: &StickerVm, at: usize, cx: &mut Context<Self>) -> AnyElement {
        /// How large it is, in its tile.
        const SIZE: f32 = 60.0;

        let still = sticker.image.clone().map(Into::into);
        let own = (sticker.sticker.width, sticker.sticker.height);
        let moving = sticker.moving.as_deref();
        let picture = self.moving(still, moving, own, (SIZE, SIZE), false, Spot::Panel);
        let picture = picture.map(img);
        let tile = div()
            .id(("sticker", at))
            .size(px(STICKER))
            .rounded(Size::radius())
            .hover(|s| s.bg(NightPalette::surface_hover()))
            .cursor_pointer()
            .flex()
            .items_center()
            .justify_center()
            .on_click(run(Action::SendSticker(sticker.sticker.clone()), cx));
        let tile = match picture {
            Some(picture) => tile.child(picture.size(px(SIZE)).object_fit(ObjectFit::Contain)),
            None => tile.text_2xl().child(sticker.emoji.clone()),
        };
        tile.into_any_element()
    }

    pub(super) fn render_picker(&mut self, p: PickerVm, cx: &mut Context<Self>) -> Div {
        /// Around what is chosen from.
        const PADDING: f32 = 8.0;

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

        let sticker_count = p.stickers.len();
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
                .child({
                    let (shown, count) = (p.stickers, sticker_count);
                    let space = (PICKER_WIDTH - PADDING * 2.0, STICKER, 6.0);
                    let sticker = move |this: &mut Self, at: usize, cx: &mut Context<Self>| {
                        this.sticker(&shown[at], at, cx)
                    };
                    let tiles = tiles("sticker-grid", count, space, sticker, cx)
                        .track_scroll(&self.picker_scroll)
                        .size_full();
                    let grid = div().relative().flex_1().min_h_0().p(px(PADDING));
                    grid.child(tiles).vertical_scrollbar(&self.picker_scroll)
                })
                .into_any_element(),
        };

        div()
            .w(px(PICKER_WIDTH))
            .h(px(360.))
            .flex()
            .flex_col()
            .child(tabs)
            .child(body)
    }
}
