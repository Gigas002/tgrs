//! The open chat: header or selection bar, pinned strip, the virtualized timeline and its
//! message rows, drawn from the session's [`ChatVm`] and [`RowVm`]s.

use gpui::{
    AnyElement, Context, Div, Focusable, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    ObjectFit, Window, div, img, list, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use tgrs_app::{
    session::{
        Action, Menu, MessageOp, Open,
        view_model::{
            chat::{ChatVm, RowVm, SponsoredVm, no_chat},
            layout::ToastAt,
            message::{ALBUM_TILE_GAP, MessageVm},
        },
    },
    theme::{
        self,
        panels::{Panel, Side},
    },
};
use tgrs_assets::Icon;
use tgrs_core::{model::TextStyle, syntax::SyntaxTokenKind};
use tgrs_gpui_ui::{
    atoms::{
        avatar::avatar_circle,
        button::{ButtonKind, icon, icon_button, text_button},
        picture::{self, Fit},
        selectable_text::{SelectableText, StyledRun},
        tag::{date_pill, unread_badge},
    },
    tokens::{Control, Lettered, NightPalette, Outlined, Size, Typeface, clear},
};
use tgrs_i18n::t;

use super::across;
use crate::app::TelegramApp;

fn corner_badge(count: i32) -> Div {
    unread_badge(count, false, false)
        .absolute()
        .top(px(-5.))
        .right(px(-3.))
}

fn corner_button(id: &'static str, bottom: f32) -> gpui::Stateful<Div> {
    div()
        .id(id)
        .absolute()
        .bottom(px(bottom))
        .right(Size::lg())
        .size(px(38.))
        .rounded_full()
        .bg(NightPalette::to_down())
        .border_1()
        .border_color(NightPalette::border())
        .shadow_md()
        .hover(|s| s.bg(NightPalette::surface_hover()))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center()
        .text_size(Size::body())
        .font_weight(gpui::FontWeight::BOLD)
}

/// Beside a quote in a bubble.
fn reply_bar(outgoing: bool) -> gpui::Rgba {
    if outgoing {
        NightPalette::reply_bar_out()
    } else {
        NightPalette::reply_bar_in()
    }
}

fn gpui_syntax_color(kind: SyntaxTokenKind) -> gpui::Rgba {
    match kind {
        SyntaxTokenKind::Keyword => gpui::rgb(0xc792ea),
        SyntaxTokenKind::String => gpui::rgb(0xc3e88d),
        SyntaxTokenKind::Comment => NightPalette::text_secondary(),
        SyntaxTokenKind::Number => gpui::rgb(0xf78c6c),
        SyntaxTokenKind::Type => gpui::rgb(0xffcb6b),
        SyntaxTokenKind::Macro => gpui::rgb(0x82aaff),
        SyntaxTokenKind::DiffAdd => gpui::rgb(0x81c784),
        SyntaxTokenKind::DiffDel => NightPalette::danger(),
        SyntaxTokenKind::Punctuation | SyntaxTokenKind::Plain => NightPalette::text_primary(),
    }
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
    pub(crate) fn render_chat_pane(
        &mut self,
        viewport_width: f32,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let at_bottom = self.timeline_list.is_scrolled_to_end().unwrap_or(true);
        let Some(vm) = self.session.chat_vm(at_bottom) else {
            return div()
                .relative()
                .flex_1()
                .h_full()
                .bg(NightPalette::bg())
                .flex()
                .items_center()
                .justify_center()
                .children(self.background())
                .child(date_pill(no_chat()));
        };
        let ChatVm {
            header: h,
            selection,
            pinned,
            corner,
            is_group,
        } = vm;
        let chat_id = h.chat_id;
        let places = self.settings.theme.panels.clone();
        let place = |panel: Panel| {
            let place = places.get(panel);
            across(place.size, place.side)
        };

        let (mut left, right) = self.buttons(Panel::Header, cx);
        if self.session.show_narrow_back(viewport_width) {
            left.insert(
                0,
                icon_button("narrow-back", Icon::Back.path(), false, cx)
                    .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::NarrowBack, cx)))
                    .into_any_element(),
            );
        }
        let header = place(Panel::Header).px(Size::lg()).justify_between();
        let header =
            if let Some(sel) = selection {
                header
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(10.))
                            .child(
                                text_button("sel-fwd", sel.forward, ButtonKind::Primary, cx)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.dispatch(Action::ForwardSelected, cx)
                                    })),
                            )
                            .child(
                                text_button("sel-copy", sel.copy, ButtonKind::Plain, cx).on_click(
                                    cx.listener(|this, _, _, cx| {
                                        this.dispatch(Action::CopySelected, cx)
                                    }),
                                ),
                            )
                            .child(
                                text_button("sel-del", sel.delete, ButtonKind::Danger, cx)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.dispatch(Action::DeleteSelected(true), cx);
                                    })),
                            ),
                    )
                    .child(
                        text_button("sel-clear", sel.cancel, ButtonKind::Quiet, cx).on_click(
                            cx.listener(|this, _, _, cx| {
                                this.dispatch(Action::ClearSelection, cx);
                            }),
                        ),
                    )
            } else {
                header
                    .gap(px(8.))
                    .children(left)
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
                                    .face(Typeface::panel_title())
                                    .text_color(NightPalette::text_primary())
                                    .child(h.title),
                            )
                            .when(!h.subtitle.is_empty(), |col| {
                                col.child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .face(Typeface::panel_subtitle())
                                        .text_color(if h.subtitle_active {
                                            NightPalette::accent_text()
                                        } else {
                                            NightPalette::text_secondary()
                                        })
                                        .child(h.subtitle),
                                )
                            }),
                    )
                    .child(div().flex().items_center().gap(px(2.)).children(right))
            };

        let pinned_bar = pinned.map(|p| {
            place(Panel::Pinned)
                .id("pinned-strip")
                .px(px(14.))
                .hover(|s| s.bg(NightPalette::surface_hover()))
                .cursor_pointer()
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
                                        .text_size(Size::small())
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(NightPalette::accent_text())
                                        .child(p.label),
                                )
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_size(Size::small())
                                        .text_color(NightPalette::text_secondary())
                                        .child(p.snippet),
                                ),
                        ),
                )
                .child(
                    icon_button("btn-pin-strip-all", Icon::Menu.path(), false, cx).on_click(
                        cx.listener(|this, _, _, cx| {
                            this.dispatch(Action::Open(Open::PinnedMessages), cx);
                        }),
                    ),
                )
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
                        .child(date_pill(day))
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
                                .text_size(Size::small())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(NightPalette::accent_text())
                                .child(label),
                        )
                        .into_any_element(),
                    Some(RowVm::Message(m)) => {
                        this.render_message_row(chat_id, &m, cx).into_any_element()
                    }
                    Some(RowVm::Sponsored(s)) => {
                        this.render_sponsored_row(&s, cx).into_any_element()
                    }
                }
            }),
        )
        .flex_1()
        .w_full();

        let (mut header, mut pinned_bar) = (Some(header), pinned_bar);
        let mut bars = |this: &mut Self, side, cx: &mut Context<Self>| -> Vec<AnyElement> {
            let panels = this.session.panels_at(&this.settings.theme.panels, side);
            let drawn = panels.into_iter().filter_map(|panel| match panel {
                Panel::Header => header.take().map(IntoElement::into_any_element),
                Panel::Pinned => pinned_bar.take().map(IntoElement::into_any_element),
                Panel::Composer => Some(this.render_composer(window, cx).into_any_element()),
                _ => None,
            });
            drawn.collect()
        };
        let over = bars(self, Side::Top, cx);
        let under = bars(self, Side::Bottom, cx);

        let mentions_y = if corner.down { 60. } else { 12. };
        let reactions_y = mentions_y + if corner.mentions > 0 { 48. } else { 0. };
        let timeline_wrap = div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .children(self.background())
            .children(self.render_status_toast(ToastAt::Messages, viewport_width))
            .child(timeline)
            .vertical_scrollbar(&self.timeline_list)
            .when(corner.reactions > 0, |w| {
                w.child(
                    corner_button("btn-unread-reactions", reactions_y)
                        .text_color(NightPalette::accent_text())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dispatch(Action::JumpNextUnreadReaction, cx);
                        }))
                        .child("♥")
                        .child(corner_badge(corner.reactions)),
                )
            })
            .when(corner.mentions > 0, |w| {
                w.child(
                    corner_button("btn-unread-mentions", mentions_y)
                        .text_color(NightPalette::text_primary())
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dispatch(Action::JumpNextMention, cx);
                        }))
                        .child("@")
                        .child(corner_badge(corner.mentions)),
                )
            })
            .when(corner.down, |w| {
                let (glyph, color) = if corner.can_return {
                    (Icon::Return, NightPalette::accent_text())
                } else {
                    (Icon::Down, NightPalette::text_primary())
                };
                w.child(
                    corner_button("btn-scroll-bottom", 12.)
                        .on_click(cx.listener(|this, ev: &gpui::ClickEvent, _, cx| {
                            this.dispatch(Action::ScrollDownOrReturn(ev.modifiers().control), cx);
                        }))
                        .child(icon(glyph.path(), 20., color))
                        .when(corner.unread > 0 && !corner.can_return, |b| {
                            b.child(corner_badge(corner.unread))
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
                cx.listener(|this, _: &MouseUpEvent, _, cx| {
                    if this.session.timeline.pressed.is_some() {
                        this.dispatch(Action::MessageRelease, cx);
                    }
                }),
            )
            .children(over)
            .child(timeline_wrap)
            .children(under.into_iter().rev())
    }

    /// The theme's picture behind the messages.
    fn background(&self) -> Option<Div> {
        let background = &self.settings.theme.background;
        let fit = match background.fit {
            theme::Fit::Cover => Fit::Cover,
            theme::Fit::Contain => Fit::Contain,
            theme::Fit::Stretch => Fit::Stretch,
            theme::Fit::Tile => Fit::Tile,
            theme::Fit::Center => Fit::Center,
        };
        let path = background.image.as_ref()?;
        Some(picture::background(path, fit, background.opacity))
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
        let style = Control::bubble(outgoing).style();
        let bubble_bg = if bare {
            clear()
        } else if outgoing {
            style.background.unwrap_or_else(NightPalette::bubble_out)
        } else {
            style.background.unwrap_or_else(NightPalette::bubble_in)
        };
        let [pad_x, pad_y] = if bare {
            [px(2.); 2]
        } else {
            style
                .padding
                .unwrap_or([Size::bubble_x(), Size::bubble_y()])
        };
        // One corner points to who wrote it
        let big = style.radius.unwrap_or_else(Size::bubble_radius);
        let small = big.min(Size::bubble_tail());

        let tails = self.settings.theme.chat.bubble_tails;
        let (tl, tr, bl, br) = if outgoing {
            let tr = if m.grouped { small } else { big };
            let br = if !m.last_in_group || tails {
                small
            } else {
                big
            };
            (big, tr, big, br)
        } else {
            let tl = if m.grouped { small } else { big };
            let bl = if !m.last_in_group || tails {
                small
            } else {
                big
            };
            (tl, big, bl, big)
        };
        let mut bubble = div()
            .min_w_0()
            .max_w(Size::bubble_width())
            .px(pad_x)
            .py(pad_y)
            .rounded_tl(tl)
            .rounded_tr(tr)
            .rounded_bl(bl)
            .rounded_br(br)
            .when(!bare, |b| b.outlined(&style))
            .bg(bubble_bg)
            .flex()
            .flex_col()
            .gap(px(3.))
            .when(m.show_sender, |b| {
                b.child(
                    div()
                        .face(Typeface::sender())
                        .text_color(NightPalette::peer(m.sender_seed))
                        .child(m.sender.clone()),
                )
            })
            .when_some(m.forwarded.clone(), |b, label| {
                b.child(
                    div()
                        .text_size(Size::small())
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
                        .border_color(reply_bar(outgoing))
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
                                        .text_size(Size::small())
                                        .font_weight(gpui::FontWeight::SEMIBOLD)
                                        .text_color(r.sender_seed.map_or_else(
                                            NightPalette::accent_text,
                                            NightPalette::peer,
                                        ))
                                        .child(r.sender),
                                )
                                .child(
                                    div()
                                        .text_size(Size::small())
                                        .overflow_hidden()
                                        .whitespace_nowrap()
                                        .text_color(NightPalette::text_secondary())
                                        .child(r.text),
                                ),
                        ),
                )
            });

        if !m.album.is_empty() {
            let mut grid = div().flex().flex_col().gap(px(ALBUM_TILE_GAP));
            for tile_row in &m.album {
                let mut row_el = div().flex().gap(px(ALBUM_TILE_GAP));
                for tile in tile_row {
                    let tid = tile.message_id;
                    let mini = tile
                        .media
                        .image
                        .is_none()
                        .then_some(tile.media.minithumbnail.as_deref())
                        .flatten()
                        .and_then(|b64| self.minithumbnail(tid, b64));
                    let visual: Option<gpui::Img> = match (&tile.media.image, &mini) {
                        (Some(path), _) => Some(img(path.clone())),
                        (None, Some(mini)) => Some(img(mini.clone())),
                        (None, None) => None,
                    };
                    let tile_box = if let Some(pic) = visual {
                        div().child(
                            pic.w(px(tile.width))
                                .h(px(tile.height))
                                .object_fit(ObjectFit::Cover)
                                .rounded(px(6.)),
                        )
                    } else {
                        div()
                            .w(px(tile.width))
                            .h(px(tile.height))
                            .rounded(px(6.))
                            .bg(NightPalette::surface_elevated())
                            .flex()
                            .items_center()
                            .justify_center()
                            .text_size(Size::small())
                            .text_color(NightPalette::text_secondary())
                            .child(tile.media.kind.label())
                    };
                    row_el = row_el.child(
                        div()
                            .id(("album-tile", tid as usize))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.dispatch(Action::Message(MessageOp::OpenMedia, tid), cx);
                            }))
                            .child(tile_box),
                    );
                }
                grid = grid.child(row_el);
            }
            bubble = bubble.child(grid);
        } else if let Some(md) = m.media.clone() {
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
                    .rounded(if md.is_sticker {
                        px(0.)
                    } else {
                        Size::radius()
                    });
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
                        .rounded(Size::radius())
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
                                .text_size(Size::small())
                                .text_color(NightPalette::text_primary())
                                .child(label),
                        )
                        .child(
                            div()
                                .text_size(Size::small())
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
            let entity = cx.entity().clone();
            let entity_move = cx.entity().clone();
            let entity_up = cx.entity().clone();
            bubble = bubble.child(
                SelectableText::new(
                    ("msg-text", mid as usize),
                    text,
                    style
                        .foreground
                        .unwrap_or_else(NightPalette::text_primary)
                        .into(),
                    NightPalette::text_selection().into(),
                )
                .styled_runs(runs)
                .accent_color(NightPalette::accent_text().into())
                .spoiler_revealed(!m.has_spoiler || m.spoiler_revealed)
                .selection(m.text_selection.clone())
                .dragging(m.text_dragging)
                .on_mouse_down(move |at, clicks, window, cx| {
                    entity.update(cx, |this, cx| {
                        let fh = this.focus_handle(cx);
                        window.focus(&fh, cx);
                        let press = Action::TextPress {
                            message_id: mid,
                            at,
                            clicks,
                        };
                        this.dispatch(press, cx);
                    });
                })
                .on_mouse_move(move |at, _, cx| {
                    entity_move.update(cx, |this, cx| {
                        this.dispatch(Action::TextDrag { at }, cx);
                    });
                })
                .on_mouse_up(move |_, cx| {
                    entity_up.update(cx, |this, cx| this.dispatch(Action::TextRelease, cx));
                }),
            );
        }

        for block in &m.code_blocks {
            let idx = block.index;
            let header = div()
                .w_full()
                .px(px(8.))
                .py(px(4.))
                .bg(NightPalette::surface_elevated())
                .flex()
                .items_center()
                .justify_between()
                .child(
                    div()
                        .text_size(Size::small())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(NightPalette::accent_text())
                        .child(block.header.clone()),
                )
                .child(
                    text_button(
                        gpui::ElementId::Name(format!("copy-code-{mid}-{idx}").into()),
                        block.copy_label,
                        ButtonKind::Plain,
                        cx,
                    )
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch(
                            Action::CopyCodeBlock {
                                message_id: mid,
                                index: idx,
                            },
                            cx,
                        );
                    })),
                );
            let mut code_lines = div().w_full().px(px(8.)).py(px(6.)).flex().flex_col();
            for line_tokens in tgrs_core::syntax::split_spans_by_line(&block.code, &block.tokens) {
                let mut line_row = div().flex().flex_wrap().face(Typeface::code());
                if line_tokens.is_empty() {
                    line_row = line_row.child(" ");
                } else {
                    for (slice, kind) in line_tokens {
                        line_row = line_row.child(
                            div()
                                .text_color(gpui_syntax_color(kind))
                                .child(slice.to_owned()),
                        );
                    }
                }
                code_lines = code_lines.child(line_row);
            }
            bubble = bubble.child(
                div()
                    .w_full()
                    .mt(px(3.))
                    .rounded(px(6.))
                    .bg(NightPalette::surface())
                    .border_1()
                    .border_color(NightPalette::border())
                    .overflow_hidden()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(code_lines),
            );
        }

        for bq in &m.blockquotes {
            let idx = bq.index;
            let bar = reply_bar(outgoing);
            let mut frame = div()
                .id(gpui::ElementId::Name(
                    format!("quote-toggle-{mid}-{idx}").into(),
                ))
                .mt(px(3.))
                .px(px(9.))
                .py(px(6.))
                .rounded(px(6.))
                .bg(NightPalette::reply_bg())
                .border_l_2()
                .border_color(bar)
                .cursor_pointer()
                .flex()
                .flex_col()
                .gap(px(3.))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dispatch(
                        Action::ToggleBlockquote {
                            message_id: mid,
                            index: idx,
                        },
                        cx,
                    );
                }))
                .child(
                    div()
                        .text_size(Size::small())
                        .text_color(NightPalette::text_secondary())
                        .child(bq.text.clone()),
                );
            if let Some(label) = bq.toggle_label {
                frame = frame.child(
                    div()
                        .text_size(Size::small())
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .text_color(NightPalette::accent_text())
                        .child(label),
                );
            }
            bubble = bubble.child(frame);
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
                            .text_size(Size::small())
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(NightPalette::accent_text())
                            .child(card.site_name.clone()),
                    )
                })
                .when(!card.title.is_empty(), |col| {
                    col.child(
                        div()
                            .text_size(Size::small())
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(NightPalette::text_primary())
                            .child(card.title.clone()),
                    )
                })
                .when(!card.description.is_empty(), |col| {
                    col.child(
                        div()
                            .text_size(Size::small())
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
                .border_color(reply_bar(outgoing))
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
                    .text_size(Size::small())
                    .text_color(NightPalette::accent_text())
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.dispatch(
                            Action::Command(tgrs_app::bridge::BackendCommand::OpenUrl(url.clone())),
                            cx,
                        );
                    }))
                    .child(icon(Icon::Link.path(), 13., NightPalette::accent_text()))
                    .child(label),
            );
        }

        if !m.reactions.is_empty() {
            bubble = bubble.child(div().flex().flex_wrap().gap(px(4.)).children(
                m.reactions.iter().enumerate().map(|(ridx, r)| {
                    let emoji = r.emoji.clone();
                    let pill = div()
                        .id(gpui::ElementId::Name(
                            format!("msg-react-{mid}-{ridx}").into(),
                        ))
                        .flex()
                        .items_center()
                        .gap(px(4.))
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
                        .text_size(Size::small())
                        .text_color(NightPalette::text_primary())
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.dispatch(
                                Action::Message(MessageOp::React(emoji.clone()), mid),
                                cx,
                            );
                        }));
                    if r.custom {
                        pill.child(icon(Icon::Star.path(), 12.0, NightPalette::text_primary()))
                            .child(r.count.to_string())
                    } else {
                        pill.child(r.label.clone())
                    }
                }),
            ));
        }

        #[cfg(feature = "bot-keyboards")]
        if !m.inline_keyboard.is_empty() {
            let kb_rows = m
                .inline_keyboard
                .iter()
                .enumerate()
                .map(|(r_idx, btn_row)| {
                    div()
                        .flex()
                        .gap(px(4.))
                        .children(btn_row.iter().enumerate().map(|(c_idx, btn)| {
                            let label = btn.text.clone();
                            let action = btn.action.clone();
                            div()
                                .id(gpui::ElementId::Name(
                                    format!("msg-ikb-{mid}-{r_idx}-{c_idx}").into(),
                                ))
                                .flex_1()
                                .px(px(8.))
                                .py(px(5.))
                                .rounded(px(6.))
                                .bg(NightPalette::surface_elevated())
                                .hover(|s| s.bg(NightPalette::surface_selected_hover()))
                                .cursor_pointer()
                                .text_size(Size::small())
                                .text_color(NightPalette::accent_text())
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    this.dispatch(
                                        Action::PressInlineButton {
                                            message_id: mid,
                                            action: action.clone(),
                                        },
                                        cx,
                                    );
                                }))
                                .child(label)
                        }))
                });
            bubble = bubble.child(div().flex().flex_col().gap(px(4.)).children(kb_rows));
        }

        let footer_color = if bare {
            NightPalette::text_primary()
        } else if outgoing {
            NightPalette::meta_out()
        } else {
            NightPalette::meta_in()
        };
        bubble = bubble.child(
            div().flex().justify_end().child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(3.))
                    .when(bare, |el| {
                        el.px(px(7.))
                            .py(px(1.))
                            .rounded(px(10.))
                            .bg(NightPalette::date_pill())
                    })
                    .face(Typeface::time())
                    .text_color(footer_color)
                    .child(m.time.clone())
                    .children(m.read.icon().map(|i| icon(i.path(), 13.0, footer_color))),
            ),
        );

        div()
            .w_full()
            .px(Size::lg())
            .pt(if m.grouped { px(2.) } else { Size::sm() })
            .pb(px(1.))
            .when(m.selected || m.highlighted, |row| {
                row.bg(NightPalette::selection_overlay())
            })
            .flex()
            .items_center()
            .justify_between()
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |this, ev: &MouseDownEvent, window, cx| {
                    this.open_menu(
                        Menu::Message {
                            chat_id,
                            message_id: mid,
                        },
                        ev.position,
                        window,
                        cx,
                    );
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                    let press = Action::MessagePress {
                        message_id: mid,
                        clicks: ev.click_count,
                        toggle: ev.modifiers.control,
                    };
                    this.dispatch(press, cx);
                }),
            )
            .on_mouse_move(cx.listener(move |this, ev: &MouseMoveEvent, _, cx| {
                let from = this.session.timeline.pressed;
                if ev.pressed_button == Some(MouseButton::Left) && from.is_some_and(|id| id != mid)
                {
                    this.dispatch(Action::MessageDrag(mid), cx);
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
                            let avatar = match &m.sender_avatar {
                                Some(path) => div()
                                    .size(Size::message_avatar())
                                    .rounded_full()
                                    .overflow_hidden()
                                    .flex_shrink_0()
                                    .child(
                                        img(path.clone())
                                            .size(Size::message_avatar())
                                            .object_fit(ObjectFit::Cover),
                                    ),
                                None => avatar_circle(
                                    m.initials.clone(),
                                    NightPalette::peer(m.sender_seed),
                                    Size::message_avatar(),
                                    false,
                                ),
                            };
                            d.child(avatar)
                        } else {
                            d.child(div().w(Size::message_avatar()).flex_shrink_0())
                        }
                    })
                    .child(bubble),
            )
    }

    fn render_sponsored_row(&self, s: &SponsoredVm, cx: &mut Context<Self>) -> Div {
        let chat_id = s.chat_id;
        let message_id = s.message_id;
        div().w_full().px(Size::lg()).py(px(6.)).child(
            div()
                .max_w(Size::bubble_width())
                .p(px(12.))
                .rounded(px(10.))
                .bg(NightPalette::surface())
                .border_1()
                .border_color(NightPalette::accent())
                .flex()
                .flex_col()
                .gap(px(6.))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .text_size(Size::small())
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                                .text_color(NightPalette::accent_text())
                                .child(s.badge),
                        )
                        .child(
                            text_button(
                                ("sponsored-about", message_id as u64),
                                s.about_label,
                                ButtonKind::Plain,
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.dispatch(
                                        Action::OpenSponsoredInfo {
                                            chat_id,
                                            message_id,
                                        },
                                        cx,
                                    );
                                },
                            )),
                        ),
                )
                .when(!s.title.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(Size::body())
                            .font_weight(gpui::FontWeight::SEMIBOLD)
                            .text_color(NightPalette::text_primary())
                            .child(s.title.clone()),
                    )
                })
                .when(!s.body.is_empty(), |d| {
                    d.child(
                        div()
                            .text_size(Size::body())
                            .text_color(NightPalette::text_secondary())
                            .child(s.body.clone()),
                    )
                })
                .when(s.has_action, |d| {
                    d.child(
                        div().pt(px(2.)).child(
                            text_button(
                                ("sponsored-open", message_id as u64),
                                s.button_text.clone(),
                                ButtonKind::Primary,
                                cx,
                            )
                            .on_click(cx.listener(
                                move |this, _, _, cx| {
                                    this.dispatch(
                                        Action::ClickSponsoredMessage {
                                            chat_id,
                                            message_id,
                                        },
                                        cx,
                                    );
                                },
                            )),
                        ),
                    )
                }),
        )
    }
}
