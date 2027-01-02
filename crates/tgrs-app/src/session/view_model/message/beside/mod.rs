//! What is beside a message, as Telegram Desktop's `Message::displayFastShare` has it.

use tgrs_core::model::{ChatKind, ForwardOrigin, MessageEntry};

use super::MessageVm;
use crate::session::{Session, view_model::menu::STRIP_REACTIONS};

/// What the button at the lower corner of a message reacts with, and then what it opens to.
pub const REACTIONS: [&str; 7] = STRIP_REACTIONS;

/// What is at the corners of a message while the pointer is over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Corners {
    /// A button to reply can be at the upper one.
    pub reply: bool,
    /// One to react can be at the lower one, with the first of [`REACTIONS`].
    pub react: bool,
    /// The one and the other are there now, and all of the reactions in the place of that.
    pub now: [bool; 3],
}

impl Corners {
    /// Something can be there: [`Action::PointedAt`] tells when the pointer is.
    ///
    /// [`Action::PointedAt`]: crate::session::Action::PointedAt
    pub const fn listens(self) -> bool {
        self.reply || self.react
    }
}

impl Session {
    /// A button to forward `msg`, shown as `m`, is beside it: that is a post of a channel, or
    /// something that a bot sent.
    pub(super) fn shares(&self, msg: &MessageEntry, m: &MessageVm) -> bool {
        if !self.config.beside.share || m.selecting || !msg.can_be_forwarded() {
            return false;
        }
        let kind = self.store.open_chat_kind();
        let has_more = m.link_card.is_some()
            || m.media.is_some()
            || !m.album.is_empty()
            || !m.files.is_empty();
        let of_bot = kind == Some(ChatKind::Bot) && !m.outgoing && has_more && !m.bare;
        of_bot || (kind != Some(ChatKind::Saved) && is_post(msg, m.outgoing, kind))
    }

    /// What is at the corners of the message shown as `m`.
    pub(super) fn corners(&self, m: &MessageVm) -> Corners {
        let of_theme = self.config.beside;
        let in_group = self.store.open_chat_kind() == Some(ChatKind::Group);
        let reply = of_theme.reply && in_group && !m.outgoing && !m.bare && !m.selecting;
        let react = of_theme.react && !m.selecting;
        let [replies, reacts, is_open] = self.timeline.pointed.buttons(m.id);
        Corners {
            reply,
            react,
            now: [reply && replies, react && reacts, react && is_open],
        }
    }
}

/// `msg` is a post of a channel, here or where it is from, or was saved from another chat. Such
/// a message has more beside it in Telegram Desktop.
pub(super) fn is_post(msg: &MessageEntry, outgoing: bool, kind: Option<ChatKind>) -> bool {
    let from = msg.forward_origin();
    match kind {
        Some(ChatKind::Channel) => msg.can_be_forwarded(),
        Some(ChatKind::Saved) => from.is_some(),
        Some(ChatKind::Private | ChatKind::Bot) => {
            let from_channel = matches!(from, Some(ForwardOrigin::Channel { .. }));
            !outgoing && from_channel && msg.can_be_forwarded()
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests;
