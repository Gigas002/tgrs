//! The open chat: header or selection bar, pinned strip, the virtualized timeline and its
//! message rows, drawn from the session's [`ChatVm`] and [`RowVm`]s.

use gpui::{
    Context, Div, Focusable, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ObjectFit,
    div, img, list, prelude::*, px, svg,
};
use tgrs_app::assets::Icon;
use tgrs_app::session::{
    Action, Menu, MessageOp, Open,
    view_model::{
        chat::{ChatVm, RowVm, no_chat},
        message::MessageVm,
    },
};
use tgrs_core::model::TextStyle;
use tgrs_core::t;
use tgrs_gpui_ui::{
    atoms::{
        avatar::avatar_circle,
        selectable_text::{SelectableText, StyledRun, word_bounds_at},
    },
    tokens::NightPalette,
};

use crate::{
    app::{MSG_MAX_WIDTH, TelegramApp, TextSelection, helpers::*},
    screens::pill,
};

fn bar_button(id: &'static str, label: String, primary: bool, danger: bool) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .px(px(14.))
        .py(px(6.))
        .rounded(px(6.))
        .when(primary, |d| {
            d.bg(NightPalette::accent())
                .hover(|s| s.bg(NightPalette::accent_hover()))
                .text_color(NightPalette::on_accent())
        })
        .when(!primary, |d| {
            d.bg(NightPalette::surface_elevated())
                .hover(|s| s.bg(NightPalette::surface_hover()))
                .text_color(if danger {
                    NightPalette::danger()
                } else {
                    NightPalette::text_primary()
                })
        })
        .text_sm()
        .cursor_pointer()
        .child(label)
}

fn corner_badge(count: i32) -> Div {
    div()
        .absolute()
        .top(px(-5.))
        .right(px(-3.))
        .px(px(5.))
        .py(px(1.))
        .rounded(px(9.))
        .bg(NightPalette::badge_unread())
        .text_xs()
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .text_color(NightPalette::on_accent())
        .child(count.to_string())
}

fn corner_button(id: &'static str, bottom: f32) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .absolute()
        .bottom(px(bottom))
        .right(px(16.))
        .size(px(38.))
        .rounded_full()
        .bg(NightPalette::surface_elevated())
        .border_1()
        .border_color(NightPalette::border())
        .shadow_md()
        .hover(|s| s.bg(NightPalette::surface_hover()))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .text_sm()
        .font_weight(gpui::FontWeight::BOLD)
}

/// A [`TextStyle`] as the selectable text's run.
fn styled_run(range: std::ops::Range<usize>, s: TextStyle) -> StyledRun {
    StyledRun {
        range,
        bold: s.bold,
        italic: s.italic,
        underline: s.underline,
        strikethrough: s.strikethrough,
        dim: s.dim,
        code: s.code,
        link: s.link,
        mention: s.mention,
        spoiler: s.spoiler,
    }
}

impl TelegramApp {
    pub(crate) fn render_chat_pane(&mut self, cx: &mut Context<Self>) -> Div {
        let Some(vm) = self.session.chat_vm() else {
            return div()
                .flex_1()
                .h_full()
                .bg(NightPalette::bg())
                .flex()
                .items_center()
                .justify_center()
                .child(pill(no_chat()));
        };
        let ChatVm {
            header: h,
            selection,
            pinned,
            corner,
            is_group,
        } = vm;
        let chat_id = h.chat_id;

        let header = if let Some(sel) = selection {
            div()
                .h(px(56.))
                .px(px(16.))
                .flex()
                .items_center()
                .justify_between()
                .bg(NightPalette::surface())
                .border_b_1()
                .border_color(NightPalette::border())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(bar_button("sel-fwd", sel.forward, true, false).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.dispatch(Action::ForwardSelected, cx)
                            }),
                        ))
                        .child(bar_button("sel-copy", sel.copy, false, false).on_click(
                            cx.listener(|this, _, _, cx| this.dispatch(Action::CopySelected, cx)),
                        ))
                        .child(bar_button("sel-del", sel.delete, false, true).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.dispatch(Action::DeleteSelected(true), cx);
                            }),
                        )),
                )
                .child(
                    div()
                        .id("sel-clear")
                        .px(px(12.))
                        .py(px(6.))
                        .rounded(px(6.))
                        .hover(|s| s.bg(NightPalette::surface_elevated()))
                        .text_sm()
                        .text_color(NightPalette::accent_text())
                        .cursor_pointer()
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dispatch(Action::ClearSelection, cx);
                        }))
                        .child(sel.cancel),
                )
        } else {
            div()
                .h(px(56.))
                .px(px(16.))
                .flex()
                .items_center()
                .justify_between()
                .gap(px(8.))
                .bg(NightPalette::surface())
                .border_b_1()
                .border_color(NightPalette::border())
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
                                .text_sm()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(NightPalette::text_primary())
                                .child(h.title),
                        )
                        .when(!h.subtitle.is_empty(), |col| {
                            col.child(
                                div()
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_xs()
                                    .text_color(if h.subtitle_active {
                                        NightPalette::accent_text()
                                    } else {
                                        NightPalette::text_secondary()
                                    })
                                    .child(h.subtitle),
                            )
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(2.))
                        .when(h.is_forum, |row| {
                            row.child(icon_btn(
                                "btn-topics",
                                Icon::Topics,
                                h.topics_open,
                                cx.listener(move |this, _, _, cx| {
                                    this.dispatch(Action::ToggleForumTopics(chat_id), cx);
                                }),
                            ))
                        })
                        .child(icon_btn(
                            "btn-search",
                            Icon::Search,
                            h.search_open,
                            cx.listener(|this, _, _, cx| {
                                this.dispatch(Action::Open(Open::SearchMessages), cx);
                            }),
                        ))
                        .child(icon_btn(
                            "btn-pins",
                            Icon::Pin,
                            h.pins_open,
                            cx.listener(|this, _, _, cx| {
                                this.dispatch(Action::Open(Open::PinnedMessages), cx);
                            }),
                        ))
                        .child(icon_btn(
                            "btn-info",
                            Icon::Info,
                            h.profile_open,
                            cx.listener(move |this, _, _, cx| {
                                this.dispatch(Action::Open(Open::Profile(chat_id)), cx);
                            }),
                        ))
                        .child(icon_btn(
                            "btn-more",
                            Icon::More,
                            false,
                            cx.listener(move |this, ev: &gpui::ClickEvent, _, cx| {
                                this.open_menu(Menu::Chat { chat_id }, ev.position(), cx);
                            }),
                        )),
                )
        };

        let pinned_bar = pinned.map(|p| {
            div()
                .id("pinned-strip")
                .h(px(44.))
                .px(px(14.))
                .bg(NightPalette::surface())
                .border_b_1()
                .border_color(NightPalette::border())
                .hover(|s| s.bg(NightPalette::surface_hover()))
                .cursor_pointer()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(10.))
                .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::CyclePinned, cx)))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .items_center()
                        .gap(px(10.))
                        .child(
                            div()
                                .w(px(3.))
                                .h(px(28.))
                                .rounded(px(2.))
                                .bg(NightPalette::accent_text())
                                .flex_shrink_0(),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .flex_col()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(NightPalette::accent_text())
                                        .child(p.label),
                                )
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_xs()
                                        .text_color(NightPalette::text_secondary())
                                        .child(p.snippet),
                                ),
                        ),
                )
                .child(icon_btn(
                    "btn-pin-strip-all",
                    Icon::Menu,
                    false,
                    cx.listener(|this, _, _, cx| {
                        this.dispatch(Action::Open(Open::PinnedMessages), cx);
                    }),
                ))
        });

        let timeline = list(
            self.timeline_list.clone(),
            cx.processor(move |this, ix, _window, cx| {
                if let Some(action) = this.session.row_shown(ix) {
                    let entity = cx.entity();
                    cx.defer(move |cx| entity.update(cx, |this, cx| this.dispatch(action, cx)));
                }
                match this.session.row_vm(ix, is_group) {
                    None => div().into_any_element(),
                    Some(RowVm::Day(day)) => div()
                        .w_full()
                        .py(px(8.))
                        .flex()
                        .justify_center()
                        .child(pill(day))
                        .into_any_element(),
                    Some(RowVm::Unread(label)) => div()
                        .w_full()
                        .my(px(6.))
                        .py(px(5.))
                        .bg(NightPalette::surface())
                        .flex()
                        .justify_center()
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(NightPalette::accent_text())
                                .child(label),
                        )
                        .into_any_element(),
                    Some(RowVm::Message(m)) => {
                        this.render_message_row(chat_id, &m, cx).into_any_element()
                    }
                }
            }),
        )
        .flex_1()
        .w_full();

        let composer_area = self.render_composer(cx);

        let timeline_wrap = div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .child(timeline)
            .when_some(corner, |w, c| {
                w.when(c.mentions > 0, |w| {
                    w.child(
                        corner_button("btn-unread-mentions", 60.)
                            .text_color(NightPalette::text_primary())
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.dispatch(Action::JumpNextMention, cx);
                            }))
                            .child("@")
                            .child(corner_badge(c.mentions)),
                    )
                })
                .child(
                    corner_button("btn-scroll-bottom", 12.)
                        .text_color(if c.can_return {
                            NightPalette::accent_text()
                        } else {
                            NightPalette::text_primary()
                        })
                        .on_click(cx.listener(|this, ev: &gpui::ClickEvent, _, cx| {
                            this.dispatch(Action::ScrollDownOrReturn(ev.modifiers().control), cx);
                        }))
                        .child(icon_view(
                            if c.can_return {
                                Icon::Return
                            } else {
                                Icon::Down
                            },
                            20.,
                            if c.can_return {
                                NightPalette::accent_text()
                            } else {
                                NightPalette::text_primary()
                            },
                        ))
                        .when(c.unread > 0 && !c.can_return, |b| {
                            b.child(corner_badge(c.unread))
                        }),
                )
            });

        div()
            .flex_1()
            .h_full()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(NightPalette::bg())
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _, _| {
                    this.dragging_select = false;
                    this.drag_anchor = None;
                }),
            )
            .on_drop(cx.listener(|this, external: &gpui::ExternalPaths, _, cx| {
                let paths: Vec<String> = external
                    .paths()
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect();
                this.dispatch(Action::DropFiles(paths), cx);
            }))
            .child(header)
            .children(pinned_bar)
            .child(timeline_wrap)
            .child(composer_area)
    }

    fn render_message_row(&mut self, chat_id: i64, m: &MessageVm, cx: &mut Context<Self>) -> Div {
        let mid = m.id;
        let outgoing = m.outgoing;
        let bare = m.bare;
        let minithumb = m
            .media
            .as_ref()
            .filter(|md| md.image.is_none())
            .and_then(|md| md.minithumbnail.as_deref())
            .and_then(|b64| self.minithumbnail(mid, b64));
        let active_sel = self
            .text_selection
            .as_ref()
            .filter(|s| s.message_id == mid)
            .map(|s| (s.range(), s.dragging));

        let bubble_bg = if bare {
            gpui::rgba(0x00000000)
        } else if outgoing {
            NightPalette::bubble_out()
        } else {
            NightPalette::bubble_in()
        };

        let mut bubble = div()
            .min_w_0()
            .max_w(px(MSG_MAX_WIDTH))
            .px(if bare { px(2.) } else { px(12.) })
            .py(if bare { px(2.) } else { px(7.) })
            .rounded_tl(px(12.))
            .rounded_tr(px(12.))
            .rounded_bl(if outgoing { px(12.) } else { px(4.) })
            .rounded_br(if outgoing { px(4.) } else { px(12.) })
            .bg(bubble_bg)
            .flex()
            .flex_col()
            .gap(px(3.))
            .when(m.show_sender, |b| {
                b.child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(NightPalette::peer(m.sender_seed))
                        .child(m.sender.clone()),
                )
            })
            .when_some(m.forwarded.clone(), |b, label| {
                b.child(
                    div()
                        .text_xs()
                        .font_weight(gpui::FontWeight::MEDIUM)
                        .text_color(NightPalette::accent_text())
                        .child(label),
                )
            })
            .when_some(m.reply.clone(), |b, r| {
                let target = r.target;
                b.child(
                    div()
                        .id(("reply-jump", mid as usize))
                        .flex()
                        .gap(px(6.))
                        .px(px(8.))
                        .py(px(3.))
                        .rounded(px(6.))
                        .bg(NightPalette::reply_bg())
                        .border_l_2()
                        .border_color(NightPalette::accent_text())
                        .when(target.is_some(), |el| {
                            el.cursor_pointer()
                                .hover(|s| s.bg(NightPalette::surface_elevated()))
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            if let Some(message_id) = target {
                                this.dispatch(
                                    Action::JumpTo {
                                        message_id,
                                        from: Some(mid),
                                    },
                                    cx,
                                );
                            }
                        }))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .min_w_0()
                                .child(
                                    div()
                                        .text_xs()
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(NightPalette::accent_text())
                                        .child(r.sender),
                                )
                                .child(
                                    div()
                                        .text_xs()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_color(NightPalette::text_secondary())
                                        .child(r.text),
                                ),
                        ),
                )
            });

        if let Some(md) = m.media.clone() {
            let (pw, ph) = md.size;
            let open = md.opens_externally;
            let visual: Option<gpui::Img> = match (&md.image, &minithumb) {
                (Some(path), _) => Some(img(path.clone())),
                (None, Some(mini)) => Some(img(mini.clone())),
                (None, None) => None,
            };
            if let Some(pic) = visual {
                let pic = pic
                    .w(px(pw))
                    .h(px(ph))
                    .object_fit(ObjectFit::Contain)
                    .rounded(px(if md.is_sticker { 0. } else { 8. }));
                bubble = if open {
                    bubble.child(
                        div()
                            .id(("media-open", mid as usize))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch(Action::Message(MessageOp::OpenMedia, mid), cx);
                            }))
                            .child(pic),
                    )
                } else {
                    bubble.child(pic)
                };
            }
            if let Some(label) = md.file_label {
                bubble = bubble.child(
                    div()
                        .id(("open-media", mid as usize))
                        .px(px(8.))
                        .py(px(5.))
                        .rounded(px(8.))
                        .bg(NightPalette::surface_elevated())
                        .hover(|s| s.bg(NightPalette::surface_hover()))
                        .cursor_pointer()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap(px(8.))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.dispatch(Action::Message(MessageOp::OpenMedia, mid), cx);
                        }))
                        .child(
                            div()
                                .text_xs()
                                .text_color(NightPalette::text_primary())
                                .child(label),
                        )
                        .child(
                            div()
                                .text_xs()
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(NightPalette::accent_text())
                                .child(t!("gui-open")),
                        ),
                );
            }
        }

        if !m.text.text.is_empty() && !bare {
            let text = m.text.text.clone();
            let runs: Vec<StyledRun> = m
                .text
                .runs
                .iter()
                .map(|r| styled_run(r.range.clone(), r.style))
                .collect();
            let (sel_range, sel_dragging) = active_sel
                .map(|(r, d)| (Some(r), d))
                .unwrap_or((None, false));
            let entity = cx.entity().clone();
            let entity_move = cx.entity().clone();
            let entity_up = cx.entity().clone();
            let text_for_sel = text.clone();
            let has_spoiler = m.has_spoiler && !m.spoiler_revealed;
            bubble = bubble.child(
                SelectableText::new(
                    ("msg-text", mid as usize),
                    text,
                    NightPalette::text_primary().into(),
                    NightPalette::text_selection().into(),
                )
                .styled_runs(runs)
                .accent_color(NightPalette::accent_text().into())
                .spoiler_revealed(!m.has_spoiler || m.spoiler_revealed)
                .selection(sel_range)
                .dragging(sel_dragging)
                .on_mouse_down(move |idx, clicks, window, cx| {
                    let text = text_for_sel.clone();
                    entity.update(cx, |this, cx| {
                        if this.session.menu.is_some() {
                            this.dispatch(Action::CloseMenu, cx);
                        }
                        let fh = this.focus_handle(cx);
                        window.focus(&fh, cx);
                        let (anchor, cursor, dragging) = if clicks >= 3 {
                            (0, text.len(), false)
                        } else if clicks == 2 {
                            let r = word_bounds_at(&text, idx);
                            (r.start, r.end, false)
                        } else {
                            (idx, idx, true)
                        };
                        this.text_selection = Some(TextSelection {
                            message_id: mid,
                            text,
                            anchor,
                            cursor,
                            dragging,
                        });
                        cx.notify();
                    });
                })
                .on_mouse_move(move |idx, _, cx| {
                    entity_move.update(cx, |this, cx| {
                        if let Some(sel) = this.text_selection.as_mut()
                            && sel.message_id == mid
                            && sel.dragging
                            && sel.cursor != idx
                        {
                            sel.cursor = idx;
                            cx.notify();
                        }
                    });
                })
                .on_mouse_up(move |_, cx| {
                    entity_up.update(cx, |this, cx| {
                        if let Some(sel) = this.text_selection.as_mut()
                            && sel.message_id == mid
                            && sel.dragging
                        {
                            sel.dragging = false;
                            if sel.anchor == sel.cursor {
                                this.text_selection = None;
                                if has_spoiler {
                                    this.dispatch(
                                        Action::Message(MessageOp::ToggleSpoiler, mid),
                                        cx,
                                    );
                                }
                            }
                            cx.notify();
                        }
                    });
                }),
            );
        }

        if let Some(card) = m.link_card.clone() {
            let url = card.url.clone();
            let text_col = div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .when(!card.site_name.is_empty(), |col| {
                    col.child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(NightPalette::accent_text())
                            .child(card.site_name.clone()),
                    )
                })
                .when(!card.title.is_empty(), |col| {
                    col.child(
                        div()
                            .text_xs()
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(NightPalette::text_primary())
                            .child(card.title.clone()),
                    )
                })
                .when(!card.description.is_empty(), |col| {
                    col.child(
                        div()
                            .text_xs()
                            .text_color(NightPalette::text_secondary())
                            .child(card.description.clone()),
                    )
                });
            let frame = div()
                .id(("link-preview", mid as usize))
                .mt(px(3.))
                .px(px(9.))
                .py(px(6.))
                .rounded(px(6.))
                .bg(NightPalette::reply_bg())
                .border_l_2()
                .border_color(NightPalette::accent_text())
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap(px(6.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dispatch(
                        Action::Command(tgrs_app::bridge::BackendCommand::OpenUrl(url.clone())),
                        cx,
                    );
                }));
            bubble = if card.large {
                bubble.child(frame.child(text_col).when_some(card.thumbnail, |c, p| {
                    c.child(
                        img(p)
                            .w_full()
                            .max_h(px(190.))
                            .rounded(px(6.))
                            .object_fit(ObjectFit::Cover),
                    )
                }))
            } else {
                bubble.child(
                    frame.child(
                        div()
                            .flex()
                            .items_start()
                            .gap(px(8.))
                            .child(text_col)
                            .when_some(card.thumbnail, |row, p| {
                                row.child(
                                    img(p)
                                        .size(px(54.))
                                        .flex_shrink_0()
                                        .rounded(px(6.))
                                        .object_fit(ObjectFit::Cover),
                                )
                            }),
                    ),
                )
            };
        }

        if let Some((url, label)) = m.bare_link.clone() {
            bubble = bubble.child(
                div()
                    .id(("msg-link", mid as usize))
                    .flex()
                    .items_center()
                    .gap(px(4.))
                    .text_xs()
                    .text_color(NightPalette::accent_text())
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch(
                            Action::Command(tgrs_app::bridge::BackendCommand::OpenUrl(url.clone())),
                            cx,
                        );
                    }))
                    .child(
                        svg()
                            .path(Icon::Link.path())
                            .size(px(13.))
                            .text_color(NightPalette::accent_text()),
                    )
                    .child(label),
            );
        }

        if !m.reactions.is_empty() {
            bubble = bubble.child(div().flex().flex_wrap().gap(px(4.)).children(
                m.reactions.iter().enumerate().map(|(ridx, r)| {
                    let emoji = r.emoji.clone();
                    div()
                        .id((
                            "msg-react",
                            (mid as usize).wrapping_mul(31).wrapping_add(ridx),
                        ))
                        .px(px(7.))
                        .py(px(1.))
                        .rounded(px(10.))
                        .bg(if r.chosen {
                            NightPalette::accent()
                        } else {
                            NightPalette::surface_elevated()
                        })
                        .hover(|s| s.bg(NightPalette::surface_selected_hover()))
                        .cursor_pointer()
                        .text_xs()
                        .text_color(NightPalette::text_primary())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.dispatch(
                                Action::Message(MessageOp::React(emoji.clone()), mid),
                                cx,
                            );
                        }))
                        .child(r.label.clone())
                }),
            ));
        }

        bubble = bubble.child(
            div().flex().justify_end().child(
                div()
                    .when(bare, |el| {
                        el.px(px(7.))
                            .py(px(1.))
                            .rounded(px(10.))
                            .bg(NightPalette::date_pill())
                    })
                    .text_xs()
                    .text_color(if bare {
                        NightPalette::text_primary()
                    } else if outgoing {
                        NightPalette::meta_out()
                    } else {
                        NightPalette::meta_in()
                    })
                    .child(m.meta.clone()),
            ),
        );

        div()
            .w_full()
            .px(px(16.))
            .pt(if m.grouped { px(2.) } else { px(7.) })
            .pb(px(1.))
            .when(m.selected || m.highlighted, |row| {
                row.bg(NightPalette::selection_overlay())
            })
            .flex()
            .items_center()
            .justify_between()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    this.open_menu(
                        Menu::Message {
                            chat_id,
                            message_id: mid,
                        },
                        ev.position,
                        cx,
                    );
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    if this.session.menu.is_some() {
                        this.dispatch(Action::CloseMenu, cx);
                    }
                    this.text_selection = None;
                    let selecting = !this.session.timeline.selected.is_empty();
                    if ev.click_count == 2 && !ev.modifiers.control && !selecting {
                        this.dispatch(Action::Message(MessageOp::Reply, mid), cx);
                        return;
                    }
                    if ev.modifiers.control || selecting {
                        this.dispatch(Action::ToggleSelect(mid), cx);
                        this.dragging_select = true;
                    }
                    this.drag_anchor = Some(mid);
                    cx.notify();
                }),
            )
            .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                if ev.pressed_button == Some(MouseButton::Left)
                    && let Some(anchor) = this.drag_anchor
                    && anchor != mid
                {
                    this.dragging_select = true;
                    this.dispatch(Action::SelectRange(anchor, mid), cx);
                }
            }))
            .child(
                div()
                    .w_full()
                    .flex()
                    .items_end()
                    .gap(px(8.))
                    .when(outgoing, |d| d.justify_end())
                    .when(!outgoing, |d| d.justify_start())
                    .when(m.avatar_column, |d| {
                        if m.show_avatar {
                            d.child(avatar_circle(
                                m.initials.clone(),
                                NightPalette::peer(m.sender_seed),
                                33.0,
                                false,
                            ))
                        } else {
                            d.child(div().w(px(33.)).flex_shrink_0())
                        }
                    })
                    .child(bubble),
            )
    }
}
