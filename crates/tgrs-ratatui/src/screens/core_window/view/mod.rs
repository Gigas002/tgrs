//! Where each pane goes: the side panes left of the chat, the reply line and the composer
//! under it.

use ratatui::layout::{Constraint, Direction, Layout, Rect};

use super::view_model::CoreVm;

/// Each pane's area; a hidden pane's is empty.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Areas {
    /// The chat list.
    pub chat_list: Rect,
    /// The archive.
    pub archive_list: Rect,
    /// A forum's topics.
    pub topic_list: Rect,
    /// The chat.
    pub chat: Rect,
    /// The reply line.
    pub reply: Rect,
    /// The composer.
    pub prompt: Rect,
}

/// Where the panes of `vm` go in `area`.
pub fn layout(area: Rect, vm: &CoreVm) -> Areas {
    let core_layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage(vm.chat_list),
            Constraint::Percentage(vm.archive_list),
            Constraint::Percentage(vm.topic_list),
            Constraint::Fill(1),
        ])
        .split(area);
    let sub_core_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Fill(1),
            Constraint::Length(vm.reply_rows.unwrap_or(0)),
            Constraint::Length(vm.prompt_rows),
        ])
        .split(core_layout[3]);
    Areas {
        chat_list: core_layout[0],
        archive_list: core_layout[1],
        topic_list: core_layout[2],
        chat: sub_core_layout[0],
        reply: sub_core_layout[1],
        prompt: sub_core_layout[2],
    }
}

#[cfg(test)]
mod tests;
