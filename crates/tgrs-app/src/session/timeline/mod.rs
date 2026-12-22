//! The open chat's timeline: the messages from the store laid out as rows (day pills,
//! the unread divider, sender groups), the multi-selection, the highlighted message,
//! jumps and the reply-return stack.

use std::collections::{HashMap, HashSet};

use tgrs_core::model::{MessageEntry, ReplyReturnStack, TdMessageSender, local_time};

/// Messages of one sender closer together than this (seconds) are drawn as one group.
pub const GROUP_GAP_SECS: i32 = 600;

/// One row of the timeline, oldest first.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimelineRow {
    /// A day pill: `Today` or a date such as `Dec 15`.
    DateDivider(String),
    /// The `N unread messages` bar before the first unread incoming message.
    UnreadDivider(usize),
    /// A message: `msg_index` is its place in [`TimelineState::messages`].
    Message {
        /// Index into [`TimelineState::messages`].
        msg_index: usize,
        /// Continues a group of the same sender (no avatar or name above it).
        is_grouped: bool,
        /// Ends a group of the same sender (anchors an incoming avatar).
        is_last_in_group: bool,
    },
}

/// Where the view should scroll the timeline to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineScroll {
    /// Reveal the row at this index of [`TimelineState::rows`].
    Row(usize),
    /// The newest message.
    Bottom,
}

/// How the rows changed in the last refresh, for views that keep per-row state
/// (GPUI's `ListState`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TimelineChange {
    /// A different chat, or the first load: start over with `len` rows.
    Reset {
        /// The new row count.
        len: usize,
    },
    /// Older history came in above: `added` rows at the top.
    Prepended {
        /// Rows added at the top.
        added: usize,
    },
    /// Anything else: `old` rows replaced by `new` rows.
    Replaced {
        /// The row count before.
        old: usize,
        /// The row count now.
        new: usize,
    },
}

/// The timeline of the open chat.
#[derive(Debug, Clone, Default)]
pub struct TimelineState {
    /// Messages of the open chat, oldest first.
    pub messages: Vec<MessageEntry>,
    /// Message id to its index in `messages`.
    pub index: HashMap<i64, usize>,
    /// Rows to draw, oldest first.
    pub rows: Vec<TimelineRow>,
    /// Multi-selected message ids.
    pub selected: HashSet<i64>,
    /// The message highlighted after a jump.
    pub highlighted: Option<i64>,
    /// Which pinned message the pinned strip shows.
    pub pinned_index: usize,
    /// Where to return to after jumping to a replied-to message.
    pub reply_returns: ReplyReturnStack,
    /// Messages whose spoilers were revealed.
    pub revealed_spoilers: HashSet<i64>,
    /// A jump `(chat_id, message_id)` waiting for that chat's history to load.
    pub pending_jump: Option<(i64, i64)>,
    /// Bumped on every refresh, for views that memoize on it.
    pub revision: u64,
}

impl TimelineState {
    /// Takes a new snapshot of the open chat's messages and lays out the rows.
    pub fn refresh(
        &mut self,
        messages: Vec<MessageEntry>,
        layout: &RowLayout,
    ) -> (TimelineChange, Option<TimelineScroll>) {
        let old = self.rows.len();
        let old_first = self.messages.first().map(MessageEntry::id);
        self.index.clear();
        self.index.reserve(messages.len());
        for (idx, m) in messages.iter().enumerate() {
            self.index.insert(m.id(), idx);
        }
        self.rows = build_rows(&messages, layout);
        let new_first = messages.first().map(MessageEntry::id);
        self.messages = messages;
        self.revision = self.revision.wrapping_add(1);
        let new = self.rows.len();
        if old == 0 || old_first.is_none() {
            let scroll = (new > 0).then_some(TimelineScroll::Bottom);
            (TimelineChange::Reset { len: new }, scroll)
        } else if new > old && new_first != old_first {
            (TimelineChange::Prepended { added: new - old }, None)
        } else {
            (TimelineChange::Replaced { old, new }, None)
        }
    }

    /// Forgets everything about the previous chat.
    pub fn clear_for_chat_switch(&mut self) {
        self.messages.clear();
        self.index.clear();
        self.rows.clear();
        self.selected.clear();
        self.highlighted = None;
        self.pinned_index = 0;
        self.reply_returns.clear();
        self.revealed_spoilers.clear();
        self.revision = self.revision.wrapping_add(1);
    }

    /// The loaded message with this id.
    pub fn message(&self, id: i64) -> Option<&MessageEntry> {
        self.index.get(&id).and_then(|&i| self.messages.get(i))
    }

    /// The row showing message `id`, if it is loaded.
    pub fn row_of(&self, id: i64) -> Option<usize> {
        let msg_idx = *self.index.get(&id)?;
        self.rows.iter().position(
            |r| matches!(r, TimelineRow::Message { msg_index, .. } if *msg_index == msg_idx),
        )
    }

    /// Highlights message `id` and says where to scroll; `None` when it isn't loaded.
    pub fn jump_to(&mut self, id: i64) -> Option<TimelineScroll> {
        let row = self.row_of(id)?;
        self.highlighted = Some(id);
        Some(TimelineScroll::Row(row))
    }

    /// The selected messages, oldest first.
    pub fn selected_messages(&self) -> Vec<&MessageEntry> {
        let mut out: Vec<&MessageEntry> = self
            .messages
            .iter()
            .filter(|m| self.selected.contains(&m.id()))
            .collect();
        out.sort_by_key(|m| m.id());
        out
    }

    /// The selected message ids, oldest first.
    pub fn selected_ids(&self) -> Vec<i64> {
        let mut ids: Vec<i64> = self.selected.iter().copied().collect();
        ids.sort_unstable();
        ids
    }

    /// Selects or deselects one message.
    pub fn toggle_selected(&mut self, id: i64) {
        if !self.selected.remove(&id) {
            self.selected.insert(id);
        }
    }

    /// Selects every loaded message between `a` and `b` (inclusive, by position).
    pub fn select_range(&mut self, a: i64, b: i64) {
        let (Some(&ia), Some(&ib)) = (self.index.get(&a), self.index.get(&b)) else {
            return;
        };
        let (lo, hi) = (ia.min(ib), ia.max(ib));
        self.selected
            .extend(self.messages[lo..=hi].iter().map(MessageEntry::id));
    }

    /// The newest message `me` sent with text, for `Up` in an empty composer.
    pub fn last_own_text_message(&self, me: i64) -> Option<&MessageEntry> {
        self.messages.iter().rev().find(|m| {
            matches!(m.sender(), TdMessageSender::User(uid) if uid == me)
                && !m.message_content_to_string().trim().is_empty()
        })
    }
}

/// What the row layout needs besides the messages.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RowLayout {
    /// The day label of today (as [`day_label`] gives it), shown as `Today`.
    pub today: String,
    /// The user's own id: their messages never count as unread.
    pub me: i64,
    /// The last read incoming message; `0` when unknown (no unread divider).
    pub last_read_inbox: i64,
    /// The word for today's pill.
    pub today_text: String,
}

/// The day label of a Unix time in local time (`Dec 15`).
pub fn day_label(unix_secs: i32) -> String {
    local_time(unix_secs).strftime("%b %d").to_string()
}

/// Lays out messages (oldest first) as rows: a pill when the day changes, the unread
/// divider before the first unread incoming message, and sender groups.
pub fn build_rows(messages: &[MessageEntry], layout: &RowLayout) -> Vec<TimelineRow> {
    let me = layout.me;
    let last_read = layout.last_read_inbox;
    let is_own = |s: TdMessageSender| matches!(s, TdMessageSender::User(uid) if uid == me);
    let unread_total = if last_read > 0 {
        messages
            .iter()
            .filter(|m| m.id() > last_read && !is_own(m.sender()))
            .count()
    } else {
        0
    };
    let days: Vec<String> = messages.iter().map(|m| day_label(m.timestamp())).collect();
    let mut rows = Vec::with_capacity(messages.len() + 8);
    let mut divider_done = false;
    for (idx, m) in messages.iter().enumerate() {
        let day = &days[idx];
        let new_day = idx == 0 || days[idx - 1] != *day;
        if new_day {
            let label = if *day == layout.today {
                layout.today_text.clone()
            } else {
                day.clone()
            };
            rows.push(TimelineRow::DateDivider(label));
        }
        let sender = m.sender();
        if !divider_done && unread_total > 0 && !is_own(sender) && m.id() > last_read {
            rows.push(TimelineRow::UnreadDivider(unread_total));
            divider_done = true;
        }
        let close_to = |other: &MessageEntry| {
            other.sender() == sender && (m.timestamp() - other.timestamp()).abs() <= GROUP_GAP_SECS
        };
        let is_grouped = !new_day && idx > 0 && close_to(&messages[idx - 1]);
        let is_last_in_group = messages
            .get(idx + 1)
            .is_none_or(|next| !close_to(next) || days[idx + 1] != *day);
        rows.push(TimelineRow::Message {
            msg_index: idx,
            is_grouped,
            is_last_in_group,
        });
    }
    rows
}

#[cfg(test)]
mod tests;
