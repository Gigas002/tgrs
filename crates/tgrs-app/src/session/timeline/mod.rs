//! The open chat's timeline: the messages from the store laid out as rows (day pills,
//! the unread divider, sender groups), the multi-selection, the highlighted message,
//! jumps and the reply-return stack.

use std::{
    collections::{HashMap, HashSet},
    ops::RangeInclusive,
    time::{Duration, Instant},
};

use tgrs_core::model::{
    MessageEntry, ReplyReturnStack, SponsoredMessage, TdMessageSender, time_in_zone,
};

use super::{pointed::Pointed, text_selection::TextSelection};

/// Messages of one sender closer together than this (seconds) are drawn as one group, unless
/// the frontend says otherwise ([`RowLayout::group_gap`]).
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
        /// All indices belonging to this grouped media album when `len() > 1`; empty for single messages.
        album_indices: Vec<usize>,
        /// Continues a group of the same sender (no avatar or name above it).
        is_grouped: bool,
        /// Ends a group of the same sender (anchors an incoming avatar).
        is_last_in_group: bool,
    },
    /// An official sponsored message shown at the bottom of a public channel.
    Sponsored(usize),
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
    /// `old` rows from `start` on are now `new` rows; the rows around them stay, though
    /// what they show may have changed.
    Spliced {
        /// The first row replaced.
        start: usize,
        /// How many rows were there.
        old: usize,
        /// How many are there now.
        new: usize,
    },
}

/// What makes a row the same row after a change.
#[derive(Debug, Clone, PartialEq, Eq)]
enum RowKey {
    Day(String),
    Unread,
    Message(i64, usize),
    Sponsored(i64),
}

/// How long until the same page of history may be asked for again: it came back empty.
const RETRY_AFTER: Duration = Duration::from_secs(5);

/// Which end of the loaded messages to load more at.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Above the oldest.
    Older,
    /// Below the newest.
    Newer,
}

/// The timeline of the open chat.
#[derive(Debug, Clone, Default)]
pub struct TimelineState {
    /// Messages of the open chat, oldest first.
    pub messages: Vec<MessageEntry>,
    /// Official sponsored messages for the open channel.
    pub sponsored: Vec<SponsoredMessage>,
    /// Sponsored messages already reported as viewed (`(chat_id, message_id)`).
    pub viewed_sponsored: HashSet<(i64, i64)>,
    /// Message id to its index in `messages`.
    pub index: HashMap<i64, usize>,
    /// Rows to draw, oldest first.
    pub rows: Vec<TimelineRow>,
    /// Multi-selected message ids.
    pub selected: HashSet<i64>,
    /// The text selected with the mouse.
    pub text_selection: Option<TextSelection>,
    /// The message the mouse went down on, where a drag over others starts.
    pub pressed: Option<i64>,
    /// The message under the pointer, for the buttons at its corners.
    pub pointed: Pointed,
    /// The message highlighted after a jump.
    pub highlighted: Option<i64>,
    /// Which pinned message the pinned strip shows.
    pub pinned_index: usize,
    /// Where to return to after jumping to a replied-to message.
    pub reply_returns: ReplyReturnStack,
    /// Messages whose spoilers were revealed.
    pub revealed_spoilers: HashSet<i64>,
    /// Expandable blockquotes currently expanded (`(message_id, block_index)`).
    pub expanded_quotes: HashSet<(i64, usize)>,
    /// A jump `(chat_id, message_id)` waiting for that chat's history to load.
    pub pending_jump: Option<(i64, i64)>,
    /// The newest message seen since the chat was opened: after a jump far back, newer
    /// ones than those loaded exist.
    newest_seen: i64,
    /// The last page asked for: at which end, from which message, and when.
    asked: Option<(Edge, i64, Instant)>,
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
        let old = self.row_keys();
        self.index.clear();
        self.index.reserve(messages.len());
        for (idx, m) in messages.iter().enumerate() {
            self.index.insert(m.id(), idx);
        }
        self.rows = build_rows(&messages, layout);
        for idx in 0..self.sponsored.len() {
            self.rows.push(TimelineRow::Sponsored(idx));
        }
        self.messages = messages;
        // Gone or edited: its offsets are of another text
        self.text_selection = self.text_selection.take().filter(|selection| {
            let message = self.index.get(&selection.message_id);
            message
                .and_then(|&i| self.messages.get(i))
                .is_some_and(|m| selection.is_of(&m.message_content_to_string()))
        });
        self.newest_seen = self.newest_seen.max(self.newest());
        self.revision = self.revision.wrapping_add(1);
        let new = self.row_keys();
        if old.is_empty() {
            let scroll = (!new.is_empty()).then_some(TimelineScroll::Bottom);
            return (TimelineChange::Reset { len: new.len() }, scroll);
        }
        let start = old.iter().zip(&new).take_while(|(a, b)| a == b).count();
        let end = old[start..]
            .iter()
            .rev()
            .zip(new[start..].iter().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let change = TimelineChange::Spliced {
            start,
            old: old.len() - start - end,
            new: new.len() - start - end,
        };
        (change, None)
    }

    fn row_keys(&self) -> Vec<RowKey> {
        self.rows
            .iter()
            .map(|row| match row {
                TimelineRow::DateDivider(day) => RowKey::Day(day.clone()),
                TimelineRow::UnreadDivider(_) => RowKey::Unread,
                TimelineRow::Message {
                    msg_index,
                    album_indices,
                    ..
                } => RowKey::Message(
                    self.messages.get(*msg_index).map_or(0, MessageEntry::id),
                    album_indices.len(),
                ),
                TimelineRow::Sponsored(idx) => {
                    RowKey::Sponsored(self.sponsored.get(*idx).map_or(0, |m| m.message_id))
                }
            })
            .collect()
    }

    fn newest(&self) -> i64 {
        self.messages.last().map_or(0, MessageEntry::id)
    }

    /// Whether newer messages than the loaded ones exist, as after a jump far back.
    pub fn misses_newer(&self) -> bool {
        !self.messages.is_empty() && self.newest() < self.newest_seen
    }

    /// The message to load more from at `edge`; `None` when there is nothing more, or this
    /// page was asked for just before.
    pub fn more_from(&self, edge: Edge, now: Instant) -> Option<i64> {
        let from = match edge {
            Edge::Older => self.messages.first().map(MessageEntry::id),
            Edge::Newer => self.misses_newer().then(|| self.newest()),
        }?;
        let asked = self.asked.is_some_and(|(e, id, at)| {
            e == edge && id == from && now.saturating_duration_since(at) < RETRY_AFTER
        });
        (!asked).then_some(from)
    }

    /// Remembers that more was asked for; whether it's worth asking, as [`Self::more_from`].
    pub fn ask_more(&mut self, edge: Edge, now: Instant) -> bool {
        let from = self.more_from(edge, now);
        if let Some(from) = from {
            self.asked = Some((edge, from, now));
        }
        from.is_some()
    }

    /// Forgets everything about the previous chat.
    pub fn clear_for_chat_switch(&mut self) {
        self.messages.clear();
        self.sponsored.clear();
        self.index.clear();
        self.rows.clear();
        self.selected.clear();
        self.text_selection = None;
        self.pressed = None;
        self.pointed = Pointed::default();
        self.highlighted = None;
        self.pinned_index = 0;
        self.reply_returns.clear();
        self.revealed_spoilers.clear();
        self.expanded_quotes.clear();
        self.newest_seen = 0;
        self.asked = None;
        self.revision = self.revision.wrapping_add(1);
    }

    /// The loaded message with this id.
    pub fn message(&self, id: i64) -> Option<&MessageEntry> {
        self.index.get(&id).and_then(|&i| self.messages.get(i))
    }

    /// The row showing message `id`, if it is loaded.
    pub fn row_of(&self, id: i64) -> Option<usize> {
        let msg_idx = *self.index.get(&id)?;
        self.rows.iter().position(|r| {
            matches!(
                r,
                TimelineRow::Message {
                    msg_index,
                    album_indices,
                    ..
                } if *msg_index == msg_idx || album_indices.contains(&msg_idx)
            )
        })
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

    /// Selects or deselects all that the row with message `id` shows: every message of an
    /// album.
    pub fn toggle_row(&mut self, id: i64) {
        let ids = self.ids_of_row(id);
        if ids.iter().all(|id| self.selected.contains(id)) {
            for id in ids {
                self.selected.remove(&id);
            }
        } else {
            self.selected.extend(ids);
        }
    }

    /// Selects all that the row with message `id` shows.
    pub fn select_row(&mut self, id: i64) {
        let ids = self.ids_of_row(id);
        self.selected.extend(ids);
    }

    /// Selects every loaded message between the rows of `a` and `b` (inclusive, by position).
    pub fn select_range(&mut self, a: i64, b: i64) {
        let (Some(a), Some(b)) = (self.span_of_row(a), self.span_of_row(b)) else {
            return;
        };
        let (lo, hi) = (*a.start().min(b.start()), *a.end().max(b.end()));
        self.selected
            .extend(self.messages[lo..=hi].iter().map(MessageEntry::id));
    }

    /// The messages drawn in one row with `id`; `id` alone when it isn't loaded.
    pub(super) fn ids_of_row(&self, id: i64) -> Vec<i64> {
        self.span_of_row(id).map_or_else(
            || vec![id],
            |span| self.messages[span].iter().map(MessageEntry::id).collect(),
        )
    }

    /// Where the messages drawn in one row with `id` are in the loaded ones.
    fn span_of_row(&self, id: i64) -> Option<RangeInclusive<usize>> {
        let at = *self.index.get(&id)?;
        let album = self.rows.iter().find_map(|row| match row {
            TimelineRow::Message { album_indices, .. } if album_indices.contains(&at) => {
                Some(*album_indices.first()?..=*album_indices.last()?)
            }
            _ => None,
        });
        Some(album.unwrap_or(at..=at))
    }

    /// The newest message `me` sent with editable text or caption, for `Up` in an empty composer.
    pub fn last_own_text_message(&self, me: i64) -> Option<&MessageEntry> {
        self.messages.iter().rev().find(|m| {
            if !matches!(m.sender(), TdMessageSender::User(uid) if uid == me) {
                return false;
            }
            match m.media() {
                Some(md) => {
                    md.kind.has_caption() && m.caption().is_some_and(|c| !c.trim().is_empty())
                }
                None => !m.message_content_to_string().trim().is_empty(),
            }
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
    /// Seconds between two messages of one group at most.
    pub group_gap: i32,
    /// Time zone used when computing day labels (`None` defaults to UTC).
    pub tz: Option<jiff::tz::TimeZone>,
}

/// The day label of a Unix time in `tz` (`Dec 15, 2026`), including the year so prior-year
/// messages on the same calendar month/day never collide with `Today`.
pub fn day_label_in_zone(unix_secs: i32, tz: &jiff::tz::TimeZone) -> String {
    time_in_zone(unix_secs, tz)
        .strftime("%b %d, %Y")
        .to_string()
}

/// The day label of a Unix time in UTC (`Dec 15`).
pub fn day_label(unix_secs: i32) -> String {
    day_label_in_zone(unix_secs, &jiff::tz::TimeZone::UTC)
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
    let tz = layout.tz.clone().unwrap_or(jiff::tz::TimeZone::UTC);
    let days: Vec<String> = messages
        .iter()
        .map(|m| day_label_in_zone(m.timestamp(), &tz))
        .collect();
    let mut rows = Vec::with_capacity(messages.len() + 8);
    let mut divider_done = false;
    let mut idx = 0;
    while idx < messages.len() {
        let m = &messages[idx];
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
        // Fold consecutive media messages sharing a non-zero `media_album_id` from the same
        // sender on the same day into one grouped collage row (up to 10 items, Telegram's limit).
        let mut end = idx + 1;
        if let Some(album_id) = m.media_album_id()
            && m.media().is_some()
        {
            while end < messages.len()
                && end - idx < 10
                && days[end] == *day
                && messages[end].sender() == sender
                && messages[end].media_album_id() == Some(album_id)
                && messages[end].media().is_some()
            {
                end += 1;
            }
        }
        let album_indices = if end - idx > 1 {
            (idx..end).collect::<Vec<_>>()
        } else {
            Vec::new()
        };
        let primary = if album_indices.is_empty() {
            idx
        } else {
            album_indices
                .iter()
                .copied()
                .find(|&i| {
                    messages[i]
                        .caption()
                        .is_some_and(|caption| !caption.trim().is_empty())
                })
                .unwrap_or(idx)
        };
        if !divider_done
            && unread_total > 0
            && !is_own(sender)
            && (idx..end).any(|i| messages[i].id() > last_read)
        {
            rows.push(TimelineRow::UnreadDivider(unread_total));
            divider_done = true;
        }
        let close_to = |anchor: &MessageEntry, other: &MessageEntry| {
            let max_gap = u64::try_from(layout.group_gap).unwrap_or(0);
            other.sender() == sender
                && i64::from(anchor.timestamp()).abs_diff(i64::from(other.timestamp())) <= max_gap
        };
        let is_grouped = !new_day && idx > 0 && close_to(m, &messages[idx - 1]);
        let is_last_in_group = messages
            .get(end)
            .is_none_or(|next| !close_to(&messages[end - 1], next) || days[end] != *day);
        rows.push(TimelineRow::Message {
            msg_index: primary,
            album_indices,
            is_grouped,
            is_last_in_group,
        });
        idx = end;
    }
    rows
}

#[cfg(test)]
mod tests;
