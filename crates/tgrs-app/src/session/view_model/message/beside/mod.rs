//! What is beside a message, as Telegram Desktop's `Message::displayFastShare` has it.

use tgrs_core::model::{ChatKind, ForwardOrigin, MessageEntry};

use super::MessageVm;
use crate::session::Session;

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
