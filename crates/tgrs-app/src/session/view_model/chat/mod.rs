//! The open chat's frame: the header (or the selection bar), the pinned strip, the corner
//! buttons, and the timeline rows.

use tgrs_assets::Icon;
use tgrs_core::model::ChatKind;
use tgrs_i18n::t;

pub mod sliding;

use super::message::MessageVm;
use crate::{
    session::{Action, Session, pointed::Pointed, timeline::TimelineRow},
    theme::chat::{CornerButtons, Dates, PinnedStrip, SelectionBar, Statuses},
};

/// Characters of a pinned message shown in the strip.
const PINNED_SNIPPET: usize = 84;

/// The header above the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatHeaderVm {
    /// The chat.
    pub chat_id: i64,
    /// Its name.
    pub title: String,
    /// Typing, the topic, online status or the forum label; may be empty.
    pub subtitle: String,
    /// The subtitle shows activity or that the person is online (accent colour).
    pub subtitle_active: bool,
}

/// The bar replacing the header while messages are selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionBarVm {
    /// How many are.
    pub count: usize,
}

/// What can be done with the selected messages.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectionOp {
    /// Forward them.
    Forward,
    /// Copy their texts.
    Copy,
    /// Delete them for everyone.
    Delete,
    /// Select none.
    Cancel,
}

impl SelectionOp {
    /// What it is called in the frontends.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Forward => "forward",
            Self::Copy => "copy",
            Self::Delete => "delete",
            Self::Cancel => "cancel",
        }
    }

    /// What does it.
    pub const fn action(self) -> Action {
        match self {
            Self::Forward => Action::ForwardSelected,
            Self::Copy => Action::CopySelected,
            Self::Delete => Action::DeleteSelected(true),
            Self::Cancel => Action::ClearSelection,
        }
    }
}

/// A button for the selected messages.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SelectionButtonVm {
    /// What it does.
    pub op: SelectionOp,
    /// What it says.
    pub label: String,
    /// How many are selected, where it doesn't say that.
    pub count: Option<String>,
}

impl SelectionBarVm {
    /// The buttons, as the theme's `[chat] selection_bar` says; without that to select none.
    pub fn buttons(&self, look: SelectionBar) -> Vec<SelectionButtonVm> {
        let count = self.count;
        let shown = match look {
            SelectionBar::Chips => vec![
                (SelectionOp::Forward, t!("chat-view-forward", count = count)),
                (SelectionOp::Copy, t!("chat-view-copy", count = count)),
                (SelectionOp::Delete, t!("chat-view-delete", count = count)),
            ],
            SelectionBar::Filled => vec![
                (
                    SelectionOp::Forward,
                    t!("chat-view-forward-capitals").to_owned(),
                ),
                (
                    SelectionOp::Delete,
                    t!("chat-view-delete-capitals").to_owned(),
                ),
            ],
        };
        let button = |(op, label)| SelectionButtonVm {
            op,
            label,
            count: (look == SelectionBar::Filled).then(|| count.to_string()),
        };
        shown.into_iter().map(button).collect()
    }

    /// The button to select none.
    pub fn cancel(&self, look: SelectionBar) -> SelectionButtonVm {
        let label = match look {
            SelectionBar::Chips => t!("chat-view-cancel"),
            SelectionBar::Filled => t!("chat-view-cancel-capitals"),
        };
        SelectionButtonVm {
            op: SelectionOp::Cancel,
            label: label.to_owned(),
            count: None,
        }
    }
}

/// The pinned-message strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedStripVm {
    /// `Pinned message`, `Pinned message #N` or `Previous message`.
    pub label: String,
    /// The message, shortened.
    pub snippet: String,
    /// The message a click jumps to.
    pub message_id: i64,
    /// Which of the pinned messages it is, from 0.
    pub index: usize,
    /// How many are pinned.
    pub count: usize,
    /// Its bar has a part for each of them, the oldest first.
    pub parts: bool,
    /// The icon of its button.
    pub icon: Icon,
    /// That button hides the strip; otherwise it lists them all.
    pub hides: bool,
}

/// The floating buttons over the timeline.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CornerVm {
    /// Unread mentions (the `@` button shows when not 0).
    pub mentions: i32,
    /// Unread reactions (the `♥` button shows when not 0).
    pub reactions: i32,
    /// Unread messages, on the down button when there is nothing to return to.
    pub unread: i32,
    /// There is a down button: something is below what is in view.
    pub down: bool,
    /// The down button returns to where a jump started (`↩`) instead of the bottom (`↓`).
    pub can_return: bool,
}

/// What is on a button over the timeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CornerFace {
    /// These letters.
    Sign(&'static str),
    /// This icon.
    Icon(Icon),
}

/// One of the floating buttons over the timeline.
#[derive(Debug, Clone, PartialEq)]
pub struct CornerButtonVm {
    /// What it is.
    pub name: &'static str,
    /// What is on it.
    pub face: CornerFace,
    /// That is in the accent color.
    pub accent: bool,
    /// How many are unread; none to show if 0.
    pub count: i32,
    /// What a press on it does.
    pub action: Action,
}

impl CornerVm {
    /// Whether there is the down button, the one for mentions, and the one for reactions.
    pub fn shown(&self) -> [bool; 3] {
        [self.down, self.mentions > 0, self.reactions > 0]
    }

    /// The buttons there are, from the lowest up, as the theme's `[chat] corner_buttons` says.
    pub fn buttons(&self, look: CornerButtons) -> Vec<CornerButtonVm> {
        self.each(look).into_iter().flatten().collect()
    }

    /// The down button, the one for mentions and the one for reactions, if they are there.
    fn each(&self, look: CornerButtons) -> [Option<CornerButtonVm>; 3] {
        let signs = look == CornerButtons::Signs;
        let returns = self.can_return && signs;
        let face = |sign, icon| match look {
            CornerButtons::Signs => sign,
            CornerButtons::Icons => CornerFace::Icon(icon),
        };
        let arrow = if returns { Icon::Return } else { Icon::Down };
        let down = CornerButtonVm {
            name: "down",
            face: face(CornerFace::Icon(arrow), Icon::DownLight),
            accent: returns,
            count: if returns { 0 } else { self.unread },
            action: Action::ScrollDownOrReturn(false),
        };
        let mention = CornerButtonVm {
            name: "next-mention",
            face: face(CornerFace::Sign("@"), Icon::MentionLight),
            accent: false,
            count: self.mentions,
            action: Action::JumpNextMention,
        };
        let reaction = CornerButtonVm {
            name: "next-reaction",
            face: face(CornerFace::Sign("♥"), Icon::HeartLight),
            accent: signs,
            count: self.reactions,
            action: Action::JumpNextUnreadReaction,
        };
        let [is_down, is_mention, is_reaction] = self.shown();
        [
            is_down.then_some(down),
            is_mention.then_some(mention),
            is_reaction.then_some(reaction),
        ]
    }
}

/// An official Telegram sponsored message rendered at the bottom of a channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsoredVm {
    /// Channel chat id.
    pub chat_id: i64,
    /// Sponsored message id.
    pub message_id: i64,
    /// "Sponsored" or "Recommended".
    pub badge: &'static str,
    /// Title of the sponsored message.
    pub title: String,
    /// Body text of the sponsored message.
    pub body: String,
    /// Action button label (falls back to "Open" when empty).
    pub button_text: String,
    /// Whether the sponsored message has a clickable destination URL.
    pub has_action: bool,
    /// Label for the disclosure / info button.
    pub about_label: &'static str,
}

/// One row of the timeline as drawn.
#[derive(Debug, Clone, PartialEq)]
pub enum RowVm {
    /// A day pill.
    Day(String),
    /// The unread divider.
    Unread(String),
    /// A message.
    Message(Box<MessageVm>),
    /// An official sponsored message in a channel.
    Sponsored(Box<SponsoredVm>),
}

/// The open chat's frame; `None` from [`Session::chat_vm`] when no chat is open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatVm {
    /// The header.
    pub header: ChatHeaderVm,
    /// The selection bar, while messages are selected.
    pub selection: Option<SelectionBarVm>,
    /// The pinned strip, when the chat has pinned messages.
    pub pinned: Option<PinnedStripVm>,
    /// The floating buttons.
    pub corner: CornerVm,
    /// The message under the pointer.
    pub pointed: Pointed,
    /// It is a group: incoming messages show avatars.
    pub is_group: bool,
}

/// What the timeline shows with no chat open.
pub fn no_chat() -> &'static str {
    t!("chat-view-empty")
}

/// The unread divider's text.
pub fn unread_label(count: usize) -> String {
    t!("chat-view-unread", count = count)
}

impl Session {
    fn pinned_strip_vm(&self) -> Option<PinnedStripVm> {
        // The newest first
        let messages = self.store.open_chat_pinned_snapshot();
        let newest = messages.first()?.id();
        let parts = self.config.pinned == PinnedStrip::Parts;
        if parts && self.hidden_pins.get(&self.open_chat_id()) == Some(&newest) {
            return None;
        }
        let count = messages.len();
        let index = self.timeline.pinned_index % count;
        let message = &messages[index];
        let numbered = |number: usize| t!("chat-view-pinned-message-number", number = number);
        let label = match (parts, index) {
            _ if count == 1 => t!("chat-view-pinned-message").to_owned(),
            (false, _) => numbered(index + 1),
            (true, 0) => t!("chat-view-pinned-message").to_owned(),
            (true, _) if count == 2 => t!("chat-view-pinned-message-previous").to_owned(),
            (true, _) => numbered(count - index),
        };
        let hides = parts && count == 1;
        Some(PinnedStripVm {
            label,
            snippet: message.pinned_strip_preview(PINNED_SNIPPET),
            message_id: message.id(),
            index,
            count,
            parts,
            icon: if hides {
                Icon::Close
            } else {
                self.icon(Icon::PinnedList)
            },
            hides,
        })
    }

    /// The open chat's frame, or `None` with no chat open. `at_bottom` is whether the last
    /// row is in view.
    pub fn chat_vm(&self, at_bottom: bool) -> Option<ChatVm> {
        let chat_id = self.open_chat_id();
        if chat_id == 0 {
            return None;
        }
        let store = &self.store;
        let is_forum = store.open_chat_is_forum();
        let tz = self.clock.time_zone();
        let today = self.today();
        let activity = store.open_chat_activity(self.clock.now_instant());
        let mut user_status = store.open_chat_user_status(today, &tz);
        if self.config.statuses == Statuses::Small {
            let mut letters = user_status.chars();
            let first = letters.next().map(char::to_lowercase);
            user_status = first.into_iter().flatten().chain(letters).collect();
        }
        let subtitle_active = activity.is_some() || store.open_chat_user_is_online();
        let subtitle = activity
            .or_else(|| {
                store
                    .open_topic()
                    .map(|t| t!("chat-view-topic", name = t.name))
            })
            .or_else(|| (!user_status.is_empty()).then_some(user_status))
            .or_else(|| {
                store
                    .profile(chat_id, today, &tz)
                    .map(|p| p.status_line())
                    .filter(|s| !s.is_empty())
            })
            .unwrap_or_else(|| {
                if is_forum {
                    t!("chat-view-forum").to_owned()
                } else {
                    String::new()
                }
            });
        let header = ChatHeaderVm {
            chat_id,
            title: store
                .name_of_open_chat_id()
                .unwrap_or_else(|| t!("chat-view-chat", id = chat_id)),
            subtitle,
            subtitle_active,
        };
        let count = self.timeline.selected.len();
        let selection = (count > 0).then_some(SelectionBarVm { count });
        let is_group = store
            .chat_state(chat_id)
            .is_some_and(|cs| cs.kind == ChatKind::Group);
        Some(ChatVm {
            header,
            selection,
            pinned: self.pinned_strip_vm(),
            corner: self.corner_vm(at_bottom),
            pointed: self.timeline.pointed,
            is_group,
        })
    }

    /// How far over their end the open chat's messages still count as being there, where the
    /// button that brings them down comes `after` so much: sooner while some are unread.
    pub fn end_within(&self, after: f32) -> f32 {
        /// How far that is while some are.
        const UNREAD: f32 = 24.0;
        let (unread, _) = self.store.open_chat_unread_counts();
        if unread > 0 { after.min(UNREAD) } else { after }
    }

    /// The buttons over the corner of the open chat's messages; see [`Self::chat_vm`].
    pub fn corner_vm(&self, at_bottom: bool) -> CornerVm {
        let (unread, mentions) = self.store.open_chat_unread_counts();
        let can_return = !self.timeline.reply_returns.is_empty();
        CornerVm {
            mentions,
            reactions: self.store.open_chat_unread_reactions(),
            unread,
            down: can_return || !at_bottom || self.timeline.misses_newer(),
            can_return,
        }
    }

    /// The day of the messages under timeline row `idx` in full: `December 26`, and its year
    /// when that is another one and more than three months away.
    pub fn day_in_full(&self, idx: usize) -> Option<String> {
        let under = self.timeline.rows.iter().skip(idx);
        let message = under.into_iter().find_map(|row| match row {
            TimelineRow::Message { msg_index, .. } => self.timeline.messages.get(*msg_index),
            _ => None,
        })?;
        let day = self.local_time(message.timestamp());
        let now = self.local_time(self.clock.now_unix() as i32);
        let months = |of: &jiff::ZonedDateTime| i32::from(of.year()) * 12 + i32::from(of.month());
        let near = day.year() == now.year() || (months(&day) - months(&now)).abs() <= 3;
        let format = if near { "%B %-d" } else { "%B %-d, %Y" };
        Some(day.strftime(format).to_string())
    }

    /// Timeline row `idx` (oldest first) as drawn.
    pub fn row_vm(&self, idx: usize, is_group: bool) -> Option<RowVm> {
        Some(match self.timeline.rows.get(idx)? {
            TimelineRow::DateDivider(day) => RowVm::Day(
                match self.config.dates {
                    Dates::Short => None,
                    Dates::Long => self.day_in_full(idx),
                }
                .unwrap_or_else(|| day.clone()),
            ),
            TimelineRow::UnreadDivider(count) => RowVm::Unread(unread_label(*count)),
            TimelineRow::Message {
                msg_index,
                album_indices,
                is_grouped,
                is_last_in_group,
            } => {
                let msg = self.timeline.messages.get(*msg_index)?;
                let album_msgs: Vec<&tgrs_core::model::MessageEntry> = album_indices
                    .iter()
                    .filter_map(|&i| self.timeline.messages.get(i))
                    .collect();
                RowVm::Message(Box::new(self.message_vm_with_album(
                    msg,
                    &album_msgs,
                    *is_grouped,
                    *is_last_in_group,
                    is_group,
                )))
            }
            TimelineRow::Sponsored(slot) => {
                let msg = self.timeline.sponsored.get(*slot)?;
                RowVm::Sponsored(Box::new(SponsoredVm {
                    chat_id: self.open_chat_id(),
                    message_id: msg.message_id,
                    badge: if msg.is_recommended {
                        t!("chat-view-recommended-badge")
                    } else {
                        t!("chat-view-sponsored-badge")
                    },
                    title: msg.title.clone(),
                    body: msg.body.clone(),
                    button_text: if msg.button_text.trim().is_empty() {
                        t!("chat-view-sponsored-open").to_owned()
                    } else {
                        msg.button_text.clone()
                    },
                    has_action: msg.has_url() || !msg.button_text.trim().is_empty(),
                    about_label: t!("chat-view-sponsored-about"),
                }))
            }
        })
    }
}

#[cfg(test)]
mod tests;
