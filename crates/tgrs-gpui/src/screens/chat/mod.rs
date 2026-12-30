//! The open chat: header or selection bar, pinned strip, the virtualized timeline and its
//! message rows, drawn from the session's [`ChatVm`] and [`RowVm`]s.

use gpui::{
    AnyElement, Context, Div, MouseButton, MouseUpEvent, Window, div, list, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use tgrs_app::{
    session::{
        Action, Open,
        view_model::{
            chat::{ChatVm, PinnedStripVm, RowVm, SelectionBarVm, SponsoredVm, no_chat},
            layout::ToastAt,
        },
    },
    theme::{
        self,
        panels::{Panel, Side},
    },
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{
        button::{ButtonKind, icon, icon_button, text_button},
        label::titles,
        picture::{self, Fit},
        tag::{date_pill, unread_badge, unread_bar},
    },
    molecules::strip::{pinned, pinned_bar, pinned_bar_of, strip_button},
    tokens::{NightPalette, Size},
};

mod message;

use super::{bar, chat_bar, outer_line};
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

/// What can be done with the selected messages, in `place`.
fn selection_bar(place: Div, vm: SelectionBarVm, cx: &mut Context<TelegramApp>) -> Div {
    let buttons = [
        (
            "sel-fwd",
            vm.forward,
            ButtonKind::Primary,
            Action::ForwardSelected,
        ),
        ("sel-copy", vm.copy, ButtonKind::Plain, Action::CopySelected),
        (
            "sel-del",
            vm.delete,
            ButtonKind::Danger,
            Action::DeleteSelected(true),
        ),
    ];
    let button = |id, label: String, kind, action: Action| {
        let button = text_button(id, label, kind, cx);
        button.on_click(cx.listener(move |this, _, _, cx| this.dispatch(action.clone(), cx)))
    };
    let buttons = buttons.map(|(id, label, kind, action)| button(id, label, kind, action));
    let cancel = button(
        "sel-clear",
        vm.cancel.to_owned(),
        ButtonKind::Quiet,
        Action::ClearSelection,
    );
    place
        .px(px(14.0))
        .gap(px(10.0))
        .children(buttons)
        .child(div().flex_1())
        .child(cancel)
}

/// The strip of pinned messages, in `place`.
fn pinned_strip(
    place: Div,
    vm: PinnedStripVm,
    cx: &mut Context<TelegramApp>,
) -> gpui::Stateful<Div> {
    let bar = if vm.parts {
        pinned_bar_of(vm.count - 1 - vm.index, vm.count)
    } else {
        pinned_bar()
    };
    let (size, action) = if vm.hides {
        (Size::strip_button(), Action::HidePinned)
    } else {
        (Size::pinned_list(), Action::Open(Open::PinnedMessages))
    };
    let button = strip_button("btn-pin-strip-all", vm.icon.path(), size, cx);
    let button =
        button.on_click(cx.listener(move |this, _, _, cx| this.dispatch(action.clone(), cx)));
    pinned(place, bar.into_any_element(), vm.label, vm.snippet, button)
        .id("pinned-strip")
        .on_click(cx.listener(|this, _, _, cx| this.dispatch(Action::CyclePinned, cx)))
}

impl TelegramApp {
    /// The chat, `width` wide in a window of `viewport_width`.
    pub(crate) fn render_chat_pane(
        &mut self,
        viewport_width: f32,
        width: f32,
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
            chat_bar(bar(place.size), place.side)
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
        let header = place(Panel::Header);
        let header = if let Some(selection) = selection {
            selection_bar(header, selection, cx)
        } else {
            let color = if h.subtitle_active {
                NightPalette::accent_text()
            } else {
                NightPalette::text_secondary()
            };
            let gap = px(if left.is_empty() { 0.0 } else { 8.0 });
            let title = titles(h.title, h.subtitle, color);
            header
                .pl(Size::header_left())
                .pr(Size::header_right())
                .gap(Size::header_gap())
                .children(left)
                .child(title.gap(Size::header_line_gap()).ml(gap))
                .children(right)
        };
        let pinned_bar = pinned.map(|pinned| pinned_strip(place(Panel::Pinned), pinned, cx));

        let timeline = list(
            self.timeline_list.clone(),
            cx.processor(move |this, ix, window, cx| {
                if let Some(action) = this.session.row_shown(ix) {
                    let entity = cx.entity();
                    cx.defer(move |cx| entity.update(cx, |this, cx| this.dispatch(action, cx)));
                }
                match this.session.row_vm(ix, is_group) {
                    None => div().into_any_element(),
                    Some(RowVm::Day(day)) => div()
                        .w_full()
                        .pt(Size::service_margin_top())
                        .pb(Size::service_margin_bottom())
                        .flex()
                        .justify_center()
                        .child(date_pill(day))
                        .into_any_element(),
                    Some(RowVm::Unread(label)) => div()
                        .w_full()
                        .pt(Size::unread_bar_top())
                        .pb(Size::unread_bar_bottom())
                        .child(unread_bar(label))
                        .into_any_element(),
                    Some(RowVm::Message(m)) => this
                        .render_message_row(chat_id, &m, width, window, cx)
                        .into_any_element(),
                    Some(RowVm::Sponsored(s)) => {
                        this.render_sponsored_row(&s, cx).into_any_element()
                    }
                }
            }),
        )
        .flex_1()
        .w_full()
        .pb(Size::list_bottom());

        let (mut header, mut pinned_bar) = (Some(header), pinned_bar);
        let mut bars = |this: &mut Self, side, cx: &mut Context<Self>| -> Vec<AnyElement> {
            let panels = this.session.panels_at(&this.settings.theme.panels, side);
            let drawn = panels.into_iter().filter_map(|panel| match panel {
                Panel::Header => header.take().map(IntoElement::into_any_element),
                Panel::Pinned => pinned_bar.take().map(IntoElement::into_any_element),
                Panel::Composer => Some(this.render_composer(window, cx).into_any_element()),
                _ => None,
            });
            let drawn = drawn.enumerate().map(|(at, bar)| {
                // The first is at the edge of the chat
                let line = (at > 0).then(|| outer_line(side)).flatten();
                match line {
                    Some(line) => {
                        let whole = div().relative().flex_shrink_0();
                        whole.child(bar).child(line).into_any_element()
                    }
                    None => bar,
                }
            });
            drawn.collect()
        };
        let over = bars(self, Side::Top, cx);
        let under = bars(self, Side::Bottom, cx);

        let lines = [(Side::Top, &over), (Side::Bottom, &under)];
        let lines = lines.into_iter().filter(|(_, bars)| !bars.is_empty());
        let lines: Vec<Div> = lines.filter_map(|(side, _)| outer_line(side)).collect();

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
            .children(lines)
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
