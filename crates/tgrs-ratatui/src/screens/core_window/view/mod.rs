//! Where each pane goes: the side panes beside the chat, the reply line and the composer over
//! or under it.

use ratatui::layout::{Constraint, Layout, Rect};

use super::view_model::CoreVm;
use crate::ui::component_name::ComponentName;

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
    let widths = vm.side_panes.iter().map(|(_, width)| *width);
    let mut columns: Vec<_> = widths.map(Constraint::Percentage).collect();
    columns.push(Constraint::Fill(1));
    let mut rows = vec![
        Constraint::Fill(1),
        Constraint::Length(vm.reply_rows.unwrap_or(0)),
        Constraint::Length(vm.prompt_rows),
    ];
    // From the edge the panes are at, wherever that is
    if vm.panes_right {
        columns.reverse();
    }
    let mut columns = Layout::horizontal(columns).split(area).to_vec();
    if vm.panes_right {
        columns.reverse();
    }
    if vm.prompt_top {
        rows.reverse();
    }
    let mut rows = Layout::vertical(rows)
        .split(columns[vm.side_panes.len()])
        .to_vec();
    if vm.prompt_top {
        rows.reverse();
    }
    let side_pane = |name: ComponentName| {
        let at = vm.side_panes.iter().position(|(pane, _)| *pane == name);
        at.map_or(Rect::ZERO, |at| columns[at])
    };
    Areas {
        chat_list: side_pane(ComponentName::ChatList),
        archive_list: side_pane(ComponentName::ArchiveList),
        topic_list: side_pane(ComponentName::TopicList),
        chat: rows[0],
        reply: rows[1],
        prompt: rows[2],
    }
}

#[cfg(test)]
mod tests;
