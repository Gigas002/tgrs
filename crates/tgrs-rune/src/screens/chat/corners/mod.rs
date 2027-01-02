//! The buttons at the corners of a message while the pointer is over it.

use std::{cell::Cell, rc::Rc};

use rune::{El, Tx, col};
use tgrs_app::session::{
    Action, MessageOp,
    pointed::{Spot, opens_up},
    view_model::message::{MessageVm, beside::REACTIONS},
};
use tgrs_i18n::t;
use tgrs_rune_ui::{
    atoms::message_time::width_on_chat,
    molecules::beside::{OPENS, ReactAt, react_button, reaction_tile, reply_button},
};

use super::super::marks;
use crate::app::{TIMELINE, TelegramApp, run};

impl TelegramApp {
    /// `shown`, which is `m` in a bubble that gets `widest` wide, with them.
    pub(super) fn with_corners(&self, shown: El, m: &MessageVm, widest: f32) -> El {
        let [replies, ..] = m.corners.now;
        if !m.corners.listens() {
            return shown;
        }
        let message_id = m.id;
        let reply = replies.then(|| {
            let reply = Action::Message(MessageOp::Reply, message_id);
            reply_button(t!("menu-reply")).on_press(run(reply))
        });
        // It is on the picture of those
        let reactions = (!self.floats(m)).then(|| self.to_react(m));
        let shown = col().max_w(widest).shrink().child(shown);
        shown
            .children(reply)
            .children(reactions.flatten())
            .on_hover_change(move |app: &mut Self, is_over, _| {
                app.dispatch(Action::PointedAt(message_id, Spot::Bubble, is_over));
            })
    }

    /// The button to react to `m`, if it is there.
    pub(super) fn to_react(&self, m: &MessageVm) -> Option<El> {
        let [_, reacts, is_open] = m.corners.now;
        reacts.then(|| {
            let at = match (m.bare, m.outgoing) {
                (true, true) if self.floats(m) => {
                    ReactAt::On(width_on_chat(&m.time, marks(m.read)))
                }
                (true, _) => ReactAt::On(0.0),
                (false, true) => ReactAt::Left,
                (false, false) if m.shares => ReactAt::BesideShare,
                (false, false) => ReactAt::Right,
            };
            let message_id = m.id;
            let tiles = REACTIONS.map(|emoji| {
                let react = Action::Message(MessageOp::React(emoji.to_owned()), message_id);
                reaction_tile(emoji).key(emoji).on_press(run(react))
            });
            react_button(at, tiles.into(), is_open, self.reacts_up).on_hover_change(
                move |app: &mut Self, is_over, tx| {
                    app.dispatch(Action::PointedAt(message_id, Spot::Reactions, is_over));
                    if is_over {
                        look_around(tx);
                    }
                },
            )
        })
    }
}

/// Opens the reactions where there is room for them.
fn look_around(tx: &mut Tx) {
    let list = Rc::new(Cell::new([0.0; 2]));
    let found = Rc::clone(&list);
    tx.read_layout(TIMELINE, move |_: &mut TelegramApp, rect, _| {
        found.set(rect.map_or([0.0; 2], |[_, y, _, height]| [y, y + height]));
    });
    tx.read_layout("react", move |app: &mut TelegramApp, rect, _| {
        if let Some([_, y, _, height]) = rect {
            app.reacts_up = opens_up([y, y + height], list.get(), OPENS);
        }
    });
}

#[cfg(test)]
mod tests;
