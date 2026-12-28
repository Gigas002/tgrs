//! How much room each pane gets, and where, from the root screen's state and the theme.

use tgrs_app::theme::panels::{Panel, Side};

use super::CoreWindow;
use crate::ui::{MAX_PROMPT_SIZE, component_name::ComponentName};

/// The panes' places.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoreVm {
    /// The panes shown beside the chat, from the terminal's edge, and their widths in
    /// percent.
    pub side_panes: Vec<(ComponentName, u16)>,
    /// They are at the right.
    pub panes_right: bool,
    /// The reply line's rows, while it shows.
    pub reply_rows: Option<u16>,
    /// The composer's rows: taller as its text wraps, up to the most rows a prompt takes; 0
    /// while hidden.
    pub prompt_rows: u16,
    /// The composer is over the chat.
    pub prompt_top: bool,
}

/// The panes' places in `window`.
pub fn build(window: &CoreWindow) -> CoreVm {
    let base = window.size_prompt + window.prompt_extra_rows;
    let rows = (base + window.app_context.prompt_extra_rows()).min(MAX_PROMPT_SIZE.max(base));
    let composer = window.composer_shown();
    let replying = window.app_context.session().composer.reply_to.is_some();
    let side_panes = window.side_panes().into_iter();
    CoreVm {
        side_panes: side_panes
            .map(|pane| (pane, window.side_pane_width(pane)))
            .collect(),
        panes_right: window.side(Panel::Chats) == Side::Right,
        reply_rows: (replying && composer).then_some(window.size_message_reply),
        prompt_rows: if composer { rows } else { 0 },
        prompt_top: window.side(Panel::Composer) == Side::Top,
    }
}

#[cfg(test)]
mod tests;
