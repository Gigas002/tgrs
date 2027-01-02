//! The buttons at the corners of a message while the pointer is over it. They are over all
//! messages, and not in the row of theirs: the rows over that one would cover them.

use std::collections::HashMap;

use tgrs_app::session::{
    Action, MessageOp,
    pointed::{Spot, opens_up},
    view_model::{
        chat::RowVm,
        message::{MessageVm, beside::REACTIONS},
    },
};
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{
        message_time::time_on_chat,
        over::{Over, over, room_of},
    },
    molecules::beside::{
        OPENS, ReactAt, ReactButton, react_button, react_heights, reply_at, reply_button,
    },
    pointer_area::{AreaEvent, pointer_area},
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{kurbo::Rect, layout::Length},
    style::Style,
    view::flex_row,
};

use super::{
    super::super::{Any, act, marks},
    pictures,
};
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// Where they are.
#[derive(Debug, Default)]
pub struct Reacting {
    /// The bubbles that have them, or the pictures without one, in the window.
    places: HashMap<i64, Rect>,
    /// All of the messages.
    list: Rect,
    /// The reactions open up, and not down.
    up: bool,
}

impl Reacting {
    /// The messages are at this place.
    pub fn messages_at(&mut self, list: Rect) {
        self.list = list;
    }

    /// Opens the reactions to a message where there is room for them.
    fn look_around(&mut self, message_id: i64) {
        if let Some(place) = self.places.get(&message_id) {
            let button = react_heights(*place).map(|y| y as f32);
            let list = [self.list.y0, self.list.y1].map(|y| y as f32);
            self.up = opens_up(button, list, OPENS as f32);
        }
    }
}

/// `bubble` of `m`, or its picture that gets `widest` wide, which tells when the pointer is over
/// it if that changes what is seen.
pub(super) fn listening(
    s: &AppState,
    bubble: impl WidgetView<AppState>,
    m: &MessageVm,
    widest: f64,
    theme: Theme,
) -> Any {
    let (message_id, listens, time_waits) = (m.id, m.corners.listens(), m.time_waits);
    if !listens && !time_waits {
        return bubble.boxed();
    }
    // The time is beside the pictures of others
    let wide = (pictures::floats(s, m) && !m.outgoing).then(|| pictures::width(m, widest, theme));
    let leaves = s.sliding.pointed().any(|id| id == message_id)
        && !s.session.timeline.pointed.is_over(message_id);
    pointer_area(bubble, move |s: &mut AppState, event| match event {
        AreaEvent::At(place) if listens => {
            let shown = s.sliding.pointed().collect::<Vec<_>>();
            let places = &mut s.reacting.places;
            places.retain(|id, _| shown.contains(id));
            let right = wide.map_or(place.x1, |wide| place.x0 + wide);
            places.insert(message_id, Rect { x1: right, ..place });
        }
        AreaEvent::Hover(is_over) => {
            if time_waits && is_over {
                s.pointed = Some(message_id);
            } else if s.pointed == Some(message_id) {
                s.pointed = None;
            }
            if listens {
                s.dispatch(Action::PointedAt(message_id, Spot::Bubble, is_over));
            }
        }
        // The row hears of the others, too
        _ => {}
    })
    .with_hover()
    .with_place(leaves)
    .boxed()
}

/// A button over the messages. It isn't boxed: a box would take the pointer all over them.
type Button = Over<Any, AppState>;

/// Those buttons, for all messages that have any: one to reply and one to react.
pub(in super::super) fn at_corners(
    s: &AppState,
    is_group: bool,
    theme: Theme,
) -> Vec<(Option<Button>, Option<Button>)> {
    let shown = s.sliding.pointed().filter_map(|message_id| {
        let place = *s.reacting.places.get(&message_id)?;
        let row = s.session.timeline.row_of(message_id)?;
        let RowVm::Message(m) = s.session.row_vm(row, is_group)? else {
            return None;
        };
        let [replies, reacts, open] = s.sliding.corners(&m).map(f64::from);
        let reply = (replies > 0.0).then(|| to_reply(message_id, place, replies, theme));
        let react = (reacts > 0.0).then(|| to_react(s, &m, place, [reacts, open], theme));
        Some((reply, react))
    });
    shown.collect()
}

/// The button to reply to the message that is at this place, and of which so much is there.
fn to_reply(message_id: i64, place: Rect, shown: f64, theme: Theme) -> Button {
    let reply = act(Action::Message(MessageOp::Reply, message_id));
    let button = reply_button(t!("menu-reply"), shown, theme, reply);
    let button = heard(button, message_id, Spot::Bubble);
    over(button.boxed(), reply_at(place))
}

/// The same to react to `m`, and how far that is open.
fn to_react(
    s: &AppState,
    m: &MessageVm,
    place: Rect,
    [shown, open]: [f64; 2],
    theme: Theme,
) -> Button {
    let message_id = m.id;
    let button = ReactButton {
        emoji: &REACTIONS,
        shown,
        open,
        opens_up: s.reacting.up,
    };
    let react = move |s: &mut AppState, emoji: &'static str| {
        let react = MessageOp::React(emoji.to_owned());
        s.dispatch(Action::Message(react, message_id));
    };
    let button = heard(
        react_button(button, theme, react),
        message_id,
        Spot::Reactions,
    );
    let at = match (m.bare, m.outgoing) {
        (true, _) => ReactAt::On,
        (false, true) => ReactAt::Left,
        (false, false) if m.shares => ReactAt::BesideShare,
        (false, false) => ReactAt::Right,
    };
    // The user's own have the time over the picture, and it is beside that
    let time = (m.outgoing && pictures::floats(s, m))
        .then(|| room_of(time_on_chat(&m.time, marks(m.read), false, theme)));
    let button = flex_row((button, time)).gap(Length::ZERO);
    over(button.boxed(), at.of(place, s.reacting.up))
}

/// `button` at a corner of this message, which tells when the pointer is over it.
fn heard(
    button: impl WidgetView<AppState>,
    message_id: i64,
    spot: Spot,
) -> impl WidgetView<AppState> {
    let area = pointer_area(button, move |s: &mut AppState, event| {
        if let AreaEvent::Hover(is_over) = event {
            if is_over && spot == Spot::Reactions {
                s.reacting.look_around(message_id);
            }
            s.dispatch(Action::PointedAt(message_id, spot, is_over));
        }
    });
    area.with_hover()
}
