//! How much room each pane gets, from the root screen's state.

use super::CoreWindow;
use crate::ui::{MAX_PROMPT_SIZE, component_name::ComponentName};

/// The panes' sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CoreVm {
    /// The chat list's width, in percent; 0 while hidden.
    pub chat_list: u16,
    /// The archive's width, in percent; 0 while hidden.
    pub archive_list: u16,
    /// The topic list's width, in percent; 0 while hidden.
    pub topic_list: u16,
    /// The reply line's rows, while it shows.
    pub reply_rows: Option<u16>,
    /// The composer's rows: taller as its text wraps, up to the most rows a prompt takes.
    pub prompt_rows: u16,
}

/// The panes' sizes in `window`.
pub fn build(window: &CoreWindow) -> CoreVm {
    let base = window.size_prompt + window.prompt_extra_rows;
    CoreVm {
        chat_list: window.size_chat_list,
        archive_list: window.side_pane_width(ComponentName::ArchiveList),
        topic_list: window.side_pane_width(ComponentName::TopicList),
        reply_rows: window
            .app_context
            .session()
            .composer
            .reply_to
            .is_some()
            .then_some(window.size_message_reply),
        prompt_rows: (base + window.app_context.prompt_extra_rows()).min(MAX_PROMPT_SIZE.max(base)),
    }
}

#[cfg(test)]
mod tests;
