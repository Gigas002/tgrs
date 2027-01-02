//! The buttons at the corners of a message while the pointer is over it.

use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, Bounds, Context, Div, Pixels, ScrollHandle, Window, canvas, point, prelude::*, px,
};
use tgrs_app::session::{
    Action, MessageOp,
    pointed::{Spot, opens_up},
    view_model::message::{MessageVm, beside::REACTIONS},
};
use tgrs_gpui_ui::{
    atoms::{above::above, label::width_of, message_time::time_on_chat},
    molecules::beside::{OPENS, ReactAt, ReactButton, react_button, reply_button},
};
use tgrs_i18n::t;

use super::{marks, on_part_click, part};
use crate::app::TelegramApp;

/// How the button to react to a message opens.
#[derive(Debug, Clone, Default)]
pub(crate) struct Reacting {
    /// Where it is.
    at: Rc<Cell<Bounds<Pixels>>>,
    /// It opens up, and not down.
    up: bool,
    /// Where the reactions are scrolled to.
    scroll: ScrollHandle,
}

impl TelegramApp {
    /// `bubble`, which is `m`, with them.
    pub(super) fn with_corners(
        &self,
        bubble: Div,
        m: &MessageVm,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !m.corners.listens() {
            return bubble.into_any_element();
        }
        let message_id = m.id;
        let [replies, ..] = self.sliding.corners(m);
        let reply = (replies > 0.0).then(|| {
            let id = part("answer", message_id);
            let button = reply_button(id, t!("menu-reply"), replies, window, cx);
            let reply = Action::Message(MessageOp::Reply, message_id);
            above(on_part_click(button, reply, cx))
        });
        // It is on the picture of those
        let react = (!self.floats(m)).then(|| self.to_react(m, window, cx));
        bubble
            .id(part("bubble", message_id))
            .on_hover(cx.listener(move |this, &is_over: &bool, _, cx| {
                this.dispatch(Action::PointedAt(message_id, Spot::Bubble, is_over), cx);
            }))
            .children(reply)
            .children(react.flatten())
            .into_any_element()
    }

    /// The button to react to `m`, if it is there.
    pub(super) fn to_react(
        &self,
        m: &MessageVm,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let [_, shown, open] = self.sliding.corners(m);
        (shown > 0.0).then(|| {
            let at = match (m.bare, m.outgoing) {
                (true, true) if self.floats(m) => {
                    let time = time_on_chat(m.time.clone(), marks(m.read));
                    ReactAt::On(width_of(time, window, cx))
                }
                (true, _) => ReactAt::On(px(0.0)),
                (false, true) => ReactAt::Left,
                (false, false) if m.shares => ReactAt::BesideShare,
                (false, false) => ReactAt::Right,
            };
            let button = ReactButton {
                at,
                emoji: &REACTIONS,
                shown,
                open,
                opens_up: self.reactions.up,
                scroll: &self.reactions.scroll,
            };
            let message_id = m.id;
            let button = react_button(part("react", message_id), button, |tile, emoji| {
                let react = MessageOp::React(emoji.to_owned());
                on_part_click(tile, Action::Message(react, message_id), cx)
            });
            let button = button.on_hover(cx.listener(move |this, &is_over: &bool, _, cx| {
                if is_over {
                    this.look_around();
                }
                this.dispatch(Action::PointedAt(message_id, Spot::Reactions, is_over), cx);
            }));
            // Where it is once it is open tells nothing
            let closed = (open <= 0.0).then(|| {
                let place = Rc::clone(&self.reactions.at);
                let look = canvas(move |bounds, _, _| place.set(bounds), |_, (), _, _| {});
                look.absolute().size_full()
            });
            above(button.children(closed)).into_any_element()
        })
    }

    /// Opens the reactions where there is room for them.
    fn look_around(&mut self) {
        let [button, list] = [
            self.reactions.at.get(),
            self.timeline_list.viewport_bounds(),
        ];
        let [button, list] = [button, list].map(|at| [at.top().into(), at.bottom().into()]);
        self.reactions.up = opens_up(button, list, OPENS.into());
        if self.reactions.up {
            self.reactions.scroll.scroll_to_bottom();
        } else {
            self.reactions.scroll.set_offset(point(px(0.0), px(0.0)));
        }
    }
}
