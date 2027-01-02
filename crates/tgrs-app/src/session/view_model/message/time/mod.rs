//! When the time of a message that is on a picture, or beside what has no bubble, is seen.

use tgrs_core::model::{ChatKind, ForwardOrigin, MediaKind, MessageEntry};

use super::MessageVm;
use crate::{session::Session, theme::chat::PictureTime};

impl Session {
    /// The time of `msg`, shown as `m`, is seen only while the pointer is over that.
    pub(super) fn time_waits(&self, msg: &MessageEntry, m: &MessageVm) -> bool {
        let on_picture = m.bare || m.has_pictures();
        if self.config.picture_time == PictureTime::Always || !on_picture {
            return false;
        }
        let kind = self.store.open_chat_kind();
        let is_last = || {
            let mut album = m.album.iter().map(|tile| tile.message_id);
            self.store.is_last(m.id) || album.any(|id| self.store.is_last(id))
        };
        let own_last = m.outgoing && kind != Some(ChatKind::Saved) && is_last();
        let media = m.media.as_ref().map(|media| media.kind);
        let always = match media {
            // The length of a video is at its other corner
            Some(MediaKind::Video | MediaKind::Animation) if !m.bare => false,
            Some(MediaKind::VideoNote) => own_last,
            _ if m.bare => {
                let own_emoji = m.outgoing && !m.emoji.is_empty();
                own_last || own_emoji || is_post(msg, m.outgoing, kind)
            }
            _ => own_last,
        };
        !always
    }
}

/// `msg` is a post of a channel, here or where it is from, or was saved from another chat. Such
/// a message has more beside it in Telegram Desktop.
fn is_post(msg: &MessageEntry, outgoing: bool, kind: Option<ChatKind>) -> bool {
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
