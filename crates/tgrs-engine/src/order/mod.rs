//! Where a chat is in its list, as a number: the larger it is, the further up. They are made as
//! TDLib makes its own, where a pinned chat is over every one that isn't.

use tgrs_core::model::{ChatPosition, ChatRecord, MessageEntry};

#[cfg(test)]
mod tests;

/// The time that pinned chats have in place of that of a message, which is never so late.
const PINNED: i64 = 2_147_000_000;
/// From one pinned chat to the next.
const STEP: i64 = 1 << 32;

/// The place of a chat whose last message is this one.
pub(crate) fn by_message(last: &MessageEntry) -> i64 {
    (i64::from(last.timestamp()) << 32) | (last.id() & 0xFFFF_FFFF)
}

/// The place of a chat that isn't pinned; at the end of the list without a message.
pub(crate) fn unpinned(chat: &ChatRecord) -> i64 {
    chat.last_message.as_ref().map_or(1, by_message).max(1)
}

/// The place of a pinned chat that is over so many others of them.
pub(crate) fn pinned(over: usize) -> i64 {
    (PINNED + over as i64) * STEP
}

/// The place of a chat that is pinned over the others of its list, which are at these.
pub(crate) fn pinned_over<'a>(others: impl Iterator<Item = &'a ChatPosition>) -> i64 {
    let highest = others.filter(|p| p.is_pinned).map(|p| p.order).max();
    highest.map_or(pinned(0), |order| order.saturating_add(STEP))
}

/// Gives a chat that an older version has saved a place like that of the others: up to 0.5.0, a
/// pinned one was under every chat with a new message.
pub(crate) fn renew(chat: &mut ChatRecord) {
    let place = chat.last_message.as_ref().map(by_message);
    for position in &mut chat.positions {
        if position.is_pinned {
            if position.order < pinned(0) {
                position.order = pinned(0) + position.order % STEP;
            }
        } else if let Some(place) = place.filter(|_| position.order > 0) {
            position.order = place;
        }
    }
}
