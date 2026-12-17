//! Message composer, reply/edit strip, inline bot popup, and sticker popover.

use gpui::{Anchor, Context, Div, ObjectFit, anchored, deferred, div, img, prelude::*, px, svg};
use tgrs_core::model::InlineResultKind;
use tgrs_gpui_ui::tokens::NightPalette;

use crate::{
    app::{TelegramApp, helpers::*},
    state::{GuiCommand, PickerTab},
};

const QUICK_EMOJIS: &[&str] = &[
    "😀", "😂", "🥰", "😎", "🤔", "😮", "😢", "😡", "👍", "👎", "❤️", "🔥", "🎉", "✨", "⚡", "🚀",
    "🙏", "👏", "🤝", "💯", "🦀", "🐧", "💻", "🎨", "📌", "📎", "🔍", "🔔", "✅", "❌", "⚠️", "💬",
];

const QUICK_GIF_TOPICS: &[&str] = &[
    "trending",
    "funny",
    "cat",
    "sunset",
    "celebrate",
    "coding",
    "rust",
    "thumbs up",
    "applause",
    "mind blown",
];

impl TelegramApp {
    pub(crate) fn render_composer(&mut self, chat_id: i64, cx: &mut Context<Self>) -> Div {
        let inline_panel = self.inline_query.as_ref().map(|iq| {
            let header_title = if iq.query.is_empty() {
                format!("@{}", iq.bot_username)
            } else {
                format!("@{} {}", iq.bot_username, iq.query)
            };
            let is_visual_grid = iq.response.as_ref().is_some_and(|resp| {
                resp.results.iter().any(|r| {
                    matches!(
                        r.kind,
                        InlineResultKind::Gif
                            | InlineResultKind::Photo
                            | InlineResultKind::Sticker
                            | InlineResultKind::Video
                    )
                })
            });

            let visual_tiles: Vec<_> = if is_visual_grid {
                iq.response
                    .as_ref()
                    .map(|resp| {
                        let query_id = resp.query_id;
                        resp.results
                            .iter()
                            .take(24)
                            .enumerate()
                            .map(|(i, res)| {
                                let result_id = res.id.clone();
                                let kind_label = res.kind.label();
                                let title = res.title.clone();
                                // Prefer playing animated WebP/GIF for GIF results, fallback to thumbnail.
                                let img_path = res
                                    .animation
                                    .as_ref()
                                    .and_then(|a| self.downloaded_files.get(&a.id).cloned())
                                    .or_else(|| {
                                        res.preview
                                            .as_ref()
                                            .and_then(|p| self.downloaded_files.get(&p.id).cloned())
                                    });
                                let has_img = img_path.is_some();
                                div()
                                    .id(("inline-tile", i))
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
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let reply_to = this.reply_to.take().map(|(id, _)| id);
                                        let silent = this.send_silent;
                                        this.composer_input.update(cx, |inp, cx| inp.clear(cx));
                                        this.inline_query = None;
                                        this.send(GuiCommand::SendInlineResult {
                                            chat_id,
                                            query_id,
                                            result_id: result_id.clone(),
                                            reply_to,
                                            silent,
                                        });
                                        cx.notify();
                                    }))
                                    .when_some(img_path, |tile, p| {
                                        tile.child(
                                            img(p).size(px(104.)).object_fit(ObjectFit::Cover),
                                        )
                                    })
                                    .when(!has_img, |tile| {
                                        tile.p(px(6.))
                                            .flex()
                                            .flex_col()
                                            .items_center()
                                            .justify_center()
                                            .gap(px(2.))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                                    .text_color(NightPalette::accent_text())
                                                    .child(kind_label),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .overflow_hidden()
                                                    .whitespace_nowrap()
                                                    .text_color(NightPalette::text_secondary())
                                                    .child(title),
                                            )
                                    })
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
            };

            let rows: Vec<_> = if !is_visual_grid {
                iq.response
                    .as_ref()
                    .map(|resp| {
                        let query_id = resp.query_id;
                        resp.results
                            .iter()
                            .take(12)
                            .enumerate()
                            .map(|(i, res)| {
                                let result_id = res.id.clone();
                                let kind_label = res.kind.label();
                                let title = res.title.clone();
                                let desc = res.description.clone();
                                div()
                                    .id(("inline-res", i))
                                    .px(px(12.))
                                    .py(px(7.))
                                    .rounded(px(6.))
                                    .hover(|s| s.bg(NightPalette::surface_hover()))
                                    .cursor_pointer()
                                    .flex()
                                    .flex_col()
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        let reply_to = this.reply_to.take().map(|(id, _)| id);
                                        let silent = this.send_silent;
                                        this.composer_input.update(cx, |inp, cx| inp.clear(cx));
                                        this.inline_query = None;
                                        this.send(GuiCommand::SendInlineResult {
                                            chat_id,
                                            query_id,
                                            result_id: result_id.clone(),
                                            reply_to,
                                            silent,
                                        });
                                        cx.notify();
                                    }))
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(NightPalette::text_primary())
                                            .child(format!("[{kind_label}] {title}")),
                                    )
                                    .when(!desc.is_empty(), |el| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(NightPalette::text_secondary())
                                                .child(desc),
                                        )
                                    })
                            })
                            .collect()
                    })
                    .unwrap_or_default()
            } else {
                Vec::new()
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
                                        .text_xs()
                                        .text_color(NightPalette::accent_text())
                                        .child("INLINE BOT"),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(NightPalette::text_primary())
                                        .child(header_title),
                                )
                                .when(iq.loading, |d| {
                                    d.child(
                                        div()
                                            .text_xs()
                                            .text_color(NightPalette::text_secondary())
                                            .child("Loading…"),
                                    )
                                }),
                        )
                        .child(icon_btn(
                            "inline-close",
                            "icons/close.svg",
                            false,
                            cx.listener(|this, _, _, cx| {
                                this.inline_query = None;
                                cx.notify();
                            }),
                        )),
                )
                .child(
                    div()
                        .id("inline-results-scroll")
                        .max_h(px(if is_visual_grid { 232. } else { 180. }))
                        .overflow_y_scroll()
                        .p(px(6.))
                        .flex()
                        .flex_col()
                        .gap(px(4.))
                        .when_some(iq.error.clone(), |d, err| {
                            d.child(
                                div()
                                    .px(px(8.))
                                    .py(px(4.))
                                    .text_xs()
                                    .text_color(NightPalette::danger())
                                    .child(err),
                            )
                        })
                        .when(is_visual_grid, |d| {
                            d.child(div().flex().flex_wrap().gap(px(6.)).children(visual_tiles))
                        })
                        .when(!is_visual_grid, |d| d.children(rows)),
                )
        });

        let mode_banner = if let Some(eid) = self.editing_message_id {
            Some(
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
                            .child(format!("Editing message #{eid}")),
                    )
                    .child(icon_btn(
                        "cancel-edit",
                        "icons/close.svg",
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.editing_message_id = None;
                            this.composer_input.update(cx, |i, cx| i.clear(cx));
                            cx.notify();
                        }),
                    )),
            )
        } else {
            self.reply_to.as_ref().map(|(rid, prev)| {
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
                            .child(format!("Replying to #{rid}: {prev}")),
                    )
                    .child(icon_btn(
                        "cancel-reply",
                        "icons/close.svg",
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.reply_to = None;
                            cx.notify();
                        }),
                    ))
            })
        };

        // Floating stickers popover anchored right above the smiley button!
        let sticker_btn = div()
            .relative()
            .child(icon_btn(
                "btn-stickers",
                "icons/emoji.svg",
                self.sticker_popover.open,
                cx.listener(|this, _, _, cx| {
                    if this.sticker_popover.open {
                        this.sticker_popover.open = false;
                    } else {
                        this.sticker_popover.open = true;
                        this.send(GuiCommand::LoadStickerSets);
                    }
                    cx.notify();
                }),
            ))
            .when(self.sticker_popover.open, |anchor_el| {
                let sets = self.sticker_popover.sets.clone();
                let active_set = self.sticker_popover.active_set.clone();
                let active_tab = self.sticker_popover.tab;
                let tabs_header = div()
                    .px(px(10.))
                    .pt(px(8.))
                    .border_b_1()
                    .border_color(NightPalette::border())
                    .flex()
                    .items_center()
                    .justify_around()
                    .children(
                        [
                            (PickerTab::Emoji, "Emoji"),
                            (PickerTab::Stickers, "Stickers"),
                            (PickerTab::Gifs, "GIFs"),
                        ]
                        .into_iter()
                        .map(|(tab, lbl)| {
                            let is_active = tab == active_tab;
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
                                    this.sticker_popover.tab = tab;
                                    if tab == PickerTab::Stickers
                                        && this.sticker_popover.sets.is_empty()
                                    {
                                        this.send(GuiCommand::LoadStickerSets);
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(if is_active {
                                            gpui::FontWeight::SEMIBOLD
                                        } else {
                                            gpui::FontWeight::MEDIUM
                                        })
                                        .text_color(if is_active {
                                            NightPalette::accent_text()
                                        } else {
                                            NightPalette::text_secondary()
                                        })
                                        .child(lbl),
                                )
                                .child(
                                    div()
                                        .w(px(48.))
                                        .h(px(2.))
                                        .rounded(px(1.))
                                        .bg(if is_active {
                                            NightPalette::accent_text()
                                        } else {
                                            gpui::rgba(0x00000000)
                                        }),
                                )
                        }),
                    );
                anchor_el.child(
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
                                        this.sticker_popover.open = false;
                                        cx.notify();
                                    }))
                                    .child(tabs_header)
                                    .when(active_tab == PickerTab::Emoji, |pop| {
                                        pop.child(
                                            div()
                                                .id("emoji-grid")
                                                .flex_1()
                                                .overflow_y_scroll()
                                                .p(px(10.))
                                                .flex()
                                                .flex_wrap()
                                                .gap(px(6.))
                                                .children(QUICK_EMOJIS.iter().enumerate().map(
                                                    |(i, &em)| {
                                                        div()
                                                            .id(("em", i))
                                                            .size(px(38.))
                                                            .rounded(px(8.))
                                                            .hover(|s| {
                                                                s.bg(NightPalette::surface_hover())
                                                            })
                                                            .cursor_pointer()
                                                            .flex()
                                                            .items_center()
                                                            .justify_center()
                                                            .text_xl()
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    this.composer_input.update(
                                                                        cx,
                                                                        |inp, cx| {
                                                                            inp.append_text(em, cx);
                                                                        },
                                                                    );
                                                                },
                                                            ))
                                                            .child(em)
                                                    },
                                                )),
                                        )
                                    })
                                    .when(active_tab == PickerTab::Gifs, |pop| {
                                        pop.child(
                                            div()
                                                .p(px(12.))
                                                .flex()
                                                .flex_col()
                                                .gap(px(8.))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(NightPalette::text_secondary())
                                                        .child("Pick a GIF search or type @gif <query> in composer:"),
                                                )
                                                .child(
                                                    div()
                                                        .flex()
                                                        .flex_wrap()
                                                        .gap(px(6.))
                                                        .children(
                                                            QUICK_GIF_TOPICS.iter().enumerate().map(
                                                                |(i, &topic)| {
                                                                    div()
                                                                        .id(("gif-q", i))
                                                                        .px(px(10.))
                                                                        .py(px(6.))
                                                                        .rounded(px(8.))
                                                                        .bg(NightPalette::surface_elevated())
                                                                        .hover(|s| {
                                                                            s.bg(NightPalette::surface_hover())
                                                                        })
                                                                        .cursor_pointer()
                                                                        .text_xs()
                                                                        .text_color(NightPalette::text_primary())
                                                                        .on_click(cx.listener(
                                                                            move |this, _, _, cx| {
                                                                                let q = format!("@gif {topic}");
                                                                                this.composer_input.update(
                                                                                    cx,
                                                                                    |inp, cx| inp.set_value(q.clone(), cx),
                                                                                );
                                                                                this.update_inline_query(&q, cx);
                                                                                this.sticker_popover.open = false;
                                                                                cx.notify();
                                                                            },
                                                                        ))
                                                                        .child(format!("@gif {topic}"))
                                                                },
                                                            ),
                                                        ),
                                                ),
                                        )
                                    })
                                    .when(active_tab == PickerTab::Stickers, |pop| {
                                        pop.child(
                                            div()
                                                .id("sticker-sets-bar")
                                                .px(px(8.))
                                                .py(px(6.))
                                                .border_b_1()
                                                .border_color(NightPalette::border())
                                                .flex()
                                                .gap(px(4.))
                                                .overflow_x_scroll()
                                                .children(sets.into_iter().map(|s| {
                                                    let sid = s.id;
                                                    let active = active_set
                                                        .as_ref()
                                                        .is_some_and(|a| a.id == sid);
                                                    div()
                                                        .id(("sset", sid as usize))
                                                        .px(px(8.))
                                                        .py(px(3.))
                                                        .rounded(px(6.))
                                                        .bg(if active {
                                                            NightPalette::surface_elevated()
                                                        } else {
                                                            NightPalette::surface()
                                                        })
                                                        .hover(|st| {
                                                            st.bg(NightPalette::surface_hover())
                                                        })
                                                        .text_xs()
                                                        .text_color(if active {
                                                            NightPalette::accent_text()
                                                        } else {
                                                            NightPalette::text_secondary()
                                                        })
                                                        .cursor_pointer()
                                                        .on_click(cx.listener(move |this, _, _, cx| {
                                                            if let Some(cached) = this
                                                                .sticker_popover
                                                                .sets
                                                                .iter()
                                                                .find(|set| set.id == sid)
                                                                .filter(|set| !set.stickers.is_empty())
                                                                .cloned()
                                                            {
                                                                this.activate_sticker_set(cached);
                                                                cx.notify();
                                                            } else {
                                                                this.send(GuiCommand::LoadStickerSet(sid));
                                                            }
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
                                                .children(
                                                    active_set
                                                        .map(|set| {
                                                            set.stickers
                                                                .into_iter()
                                                                .map(|st| {
                                                                    let path = st
                                                                        .preview
                                                                        .as_ref()
                                                                        .or(st.preview_fallback.as_ref())
                                                                        .and_then(|p| {
                                                                            self.downloaded_files
                                                                                .get(&p.id)
                                                                                .cloned()
                                                                        });
                                                                    let has_img = path.is_some();
                                                                    let emoji = st.emoji.clone();
                                                                    let st_send = st.clone();
                                                                    div()
                                                                        .id(("st", st.file_id as usize))
                                                                        .size(px(68.))
                                                                        .rounded(px(8.))
                                                                        .hover(|s| {
                                                                            s.bg(NightPalette::surface_hover())
                                                                        })
                                                                        .cursor_pointer()
                                                                        .flex()
                                                                        .items_center()
                                                                        .justify_center()
                                                                        .on_click(cx.listener(
                                                                            move |this, _, _, cx| {
                                                                                this.send(
                                                                                    GuiCommand::SendSticker {
                                                                                        chat_id,
                                                                                        sticker: st_send.clone(),
                                                                                    },
                                                                                );
                                                                                this.sticker_popover.open =
                                                                                    false;
                                                                                cx.notify();
                                                                            },
                                                                        ))
                                                                        .when_some(path, |cell, p| {
                                                                            cell.child(
                                                                                img(p)
                                                                                    .size(px(60.))
                                                                                    .object_fit(
                                                                                        ObjectFit::Contain,
                                                                                    ),
                                                                            )
                                                                        })
                                                                        .when(!has_img, |cell| {
                                                                            cell.text_2xl().child(emoji)
                                                                        })
                                                                })
                                                                .collect::<Vec<_>>()
                                                        })
                                                        .unwrap_or_default(),
                                                ),
                                        )
                                    }),
                            ),
                    )
                    .priority(2),
                )
            });

        div()
            .flex()
            .flex_col()
            .children(inline_panel)
            .children(mode_banner)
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
                        cx.listener(|this, _, _, _| {
                            this.send(GuiCommand::PickFiles);
                        }),
                    ))
                    .child(icon_btn(
                        "btn-paste",
                        "icons/paste.svg",
                        false,
                        cx.listener(|this, _, _, _| {
                            this.send(GuiCommand::PasteAttachment);
                        }),
                    ))
                    .child(
                        div()
                            .flex_1()
                            .px(px(8.))
                            .py(px(6.))
                            .text_sm()
                            .child(self.composer_input.clone()),
                    )
                    .child(sticker_btn)
                    .child(icon_btn(
                        "btn-silent",
                        if self.send_silent {
                            "icons/bell_off.svg"
                        } else {
                            "icons/bell.svg"
                        },
                        self.send_silent,
                        cx.listener(|this, _, _, cx| {
                            this.send_silent = !this.send_silent;
                            cx.notify();
                        }),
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
                                this.send_composer_message(cx);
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
}
