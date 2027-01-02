//! The open chat: header or selection bar, pinned strip, the virtualized timeline and its
//! message rows, drawn from the session's [`ChatVm`] and [`RowVm`]s.

use std::time::Instant;

use gpui::{
    AnyElement, ClickEvent, Context, Div, ListState, MouseButton, MouseUpEvent, Pixels, Window,
    div, list, prelude::*, px,
};
use gpui_component::scroll::ScrollableElement;
use tgrs_app::{
    session::{
        Action, Open,
        view_model::{
            chat::{
                ChatVm, CornerFace, PinnedStripVm, RowVm, SelectionBarVm, SelectionButtonVm,
                SelectionOp, SponsoredVm, no_chat, sliding::Sliding,
            },
            layout::ToastAt,
        },
    },
    theme::{
        self,
        chat::{CornerButtons, SelectionBar},
        motion::Chat,
        panels::{Panel, Side},
    },
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{
        button::{ButtonKind, icon_button, text_button},
        label::titles,
        picture::{self, Fit},
        tag::{date_pill, unread_bar},
    },
    molecules::{
        corner_button::{self, CornerButton, corner_button},
        selection::{selection_button, selection_cancel},
        sliding::making_way,
        strip::{pinned, pinned_bar, pinned_bar_of, strip_button},
    },
    tokens::{NightPalette, Size},
};

mod message;

pub(crate) use message::Reacting;

use super::{bar, chat_bar, on_click, outer_line};
use crate::app::TelegramApp;

/// How far `timeline` is from its end. That it has rows which were never seen, and aren't measured
/// yet, doesn't matter: they are over what is seen.
fn away(timeline: &ListState) -> Pixels {
    let end = timeline.max_offset_for_scrollbar().y;
    end + timeline.scroll_px_offset_for_scrollbar().y
}

/// The buttons over the timeline's corner, as `look` says: unread reactions, unread mentions, and
/// down/return.
fn buttons_of(vm: &Sliding, look: CornerButtons, cx: &Context<TelegramApp>) -> Vec<Div> {
    let shown = vm.corner().into_iter().map(|(vm, place)| {
        let button = CornerButton {
            name: vm.name,
            face: match vm.face {
                CornerFace::Sign(sign) => corner_button::CornerFace::Sign(sign),
                CornerFace::Icon(icon) => corner_button::CornerFace::Icon(icon.path()),
            },
            accent: vm.accent,
            count: vm.count,
            count_on_top: look == CornerButtons::Icons,
        };
        let from_below = matches!(vm.action, Action::ScrollDownOrReturn(_));
        let press = cx.listener(move |this: &mut TelegramApp, click: &ClickEvent, _, cx| {
            let action = match vm.action {
                Action::ScrollDownOrReturn(_) => {
                    Action::ScrollDownOrReturn(click.modifiers().control)
                }
                ref action => action.clone(),
            };
            this.dispatch(action, cx);
        });
        let size = Size::corner_button();
        let (right, bottom) = (Size::corner_right(), Size::corner_bottom());
        let above = (size + Size::corner_gap()) * place.below;
        let (beside, under) = if from_below {
            (px(0.0), (size + bottom) * place.left)
        } else {
            ((size + right) * place.left, px(0.0))
        };
        let button = corner_button(button, |button| button.on_click(press));
        button
            .absolute()
            .right(right - beside)
            .bottom(bottom + above - under)
    });
    shown.collect()
}

/// What can be done with the selected messages, in `place`.
fn selection_bar(
    place: Div,
    vm: &SelectionBarVm,
    look: SelectionBar,
    cx: &Context<TelegramApp>,
) -> Div {
    let buttons = vm.buttons(look);
    let cancel = vm.cancel(look);
    let space = div().flex_1();
    if look == SelectionBar::Filled {
        let last = buttons.len().saturating_sub(1);
        let buttons = buttons.into_iter().enumerate().map(|(at, button)| {
            let count = button.count.unwrap_or_default();
            let ends = [at == 0, at == last];
            let shown = selection_button(button.op.name(), button.label, count, ends);
            on_click(shown, button.op.action(), cx)
        });
        let shown = selection_cancel(cancel.op.name(), cancel.label);
        let cancel = on_click(shown, cancel.op.action(), cx);
        let gap = Size::selection_gap();
        let place = place.px(gap).gap(gap).children(buttons);
        return place.child(space).child(cancel);
    }
    let button = |button: SelectionButtonVm| {
        let kind = match button.op {
            SelectionOp::Forward => ButtonKind::Primary,
            SelectionOp::Copy => ButtonKind::Plain,
            SelectionOp::Delete => ButtonKind::Danger,
            SelectionOp::Cancel => ButtonKind::Quiet,
        };
        let action = button.op.action();
        let shown = text_button(button.op.name(), button.label, kind, cx);
        shown.on_click(cx.listener(move |this, _, _, cx| this.dispatch(action.clone(), cx)))
    };
    place
        .px(px(14.0))
        .gap(px(10.0))
        .children(buttons.into_iter().map(button))
        .child(space)
        .child(button(cancel))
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
        let scale = window.scale_factor();
        let within = self.session.end_within(Size::corner_after().into());
        let at_bottom = away(&self.timeline_list) <= px(within);
        let vm = self.session.chat_vm(at_bottom);
        let corner_buttons = self.settings.theme.chat.corner_buttons;
        let slides = self.settings.theme.motion.chat == Chat::Slide && !cx.reduce_motion();
        self.sliding
            .follow(vm.as_ref(), corner_buttons, Instant::now(), slides);
        if self.sliding.is_moving() {
            window.request_animation_frame();
        }
        let Some(vm) = vm else {
            return div()
                .relative()
                .flex_1()
                .h_full()
                .bg(NightPalette::bg())
                .flex()
                .items_center()
                .justify_center()
                .children(self.background())
                .children(self.render_decorations(
                    theme::decorations::Target::Chat,
                    theme::decorations::Layer::Behind,
                    scale,
                ))
                .child(date_pill(no_chat()))
                .children(self.render_decorations(
                    theme::decorations::Target::Chat,
                    theme::decorations::Layer::Above,
                    scale,
                ));
        };
        let ChatVm {
            header: h,
            pinned,
            is_group,
            ..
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
        let header = |place: Div| {
            let color = if h.subtitle_active {
                NightPalette::accent_text()
            } else {
                NightPalette::text_secondary()
            };
            let gap = px(if left.is_empty() { 0.0 } else { 8.0 });
            let title = titles(h.title, h.subtitle, color);
            place
                .pl(Size::header_left())
                .pr(Size::header_right())
                .gap(Size::header_gap())
                .children(left)
                .child(title.gap(Size::header_line_gap()).ml(gap))
                .children(right)
        };
        let top = place(Panel::Header);
        let header = if let Some((selection, over)) = self.sliding.bar() {
            let look = self.settings.theme.chat.selection_bar;
            let selected = |place| selection_bar(place, selection, look, cx);
            if over > 0.0 {
                let high = px(places.get(Panel::Header).size);
                making_way(top, high, over, selected, header)
            } else {
                selected(top)
            }
        } else {
            header(top)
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
                Panel::Composer => Some(this.render_composer(width, window, cx).into_any_element()),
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

        let corner_buttons = buttons_of(&self.sliding, corner_buttons, cx);
        let timeline_wrap = div()
            .relative()
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .children(self.background())
            .children(self.render_decorations(
                theme::decorations::Target::Chat,
                theme::decorations::Layer::Behind,
                scale,
            ))
            .children(self.render_status_toast(ToastAt::Messages))
            .child(timeline)
            .children(self.render_decorations(
                theme::decorations::Target::Chat,
                theme::decorations::Layer::Above,
                scale,
            ))
            .vertical_scrollbar(&self.timeline_list)
            .children(lines)
            .children(corner_buttons);

        let [at_left, at_right] = self.corners;
        div()
            .flex_1()
            .h_full()
            .min_w_0()
            .flex()
            .flex_col()
            .bg(NightPalette::bg())
            .rounded_bl(at_left)
            .rounded_br(at_right)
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
