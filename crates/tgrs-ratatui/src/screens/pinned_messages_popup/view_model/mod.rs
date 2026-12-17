//! What the pinned messages popup shows: where it is among the pinned messages, and the
//! message in full.

use super::PinnedMessagesPopup;
use crate::widgets::message::{self, FullProps};

/// The pinned messages popup.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinnedVm {
    /// The frame's title: which of how many.
    pub title: String,
    /// Above the message.
    pub heading: String,
    /// The message.
    pub message: FullProps,
    /// The keys.
    pub hint: String,
}

/// What `popup` shows: None while it's closed or has no message.
pub fn build(popup: &PinnedMessagesPopup) -> Option<PinnedVm> {
    if !popup.visible {
        return None;
    }
    let entry = popup.messages.get(popup.index)?;
    let myself = entry.sender_id() == popup.app_context.store().me();
    Some(PinnedVm {
        title: format!("{}/{}", popup.index + 1, popup.messages.len()),
        heading: "Pinned messages:".to_owned(),
        message: message::full_props(entry, myself, &popup.app_context, true),
        hint: "↑/k older  ↓/j newer  Enter jump  o open media  Esc close".to_owned(),
    })
}

#[cfg(test)]
mod tests;
