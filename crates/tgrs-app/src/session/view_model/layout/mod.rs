//! Which panels are drawn now, where the theme has them.

use crate::{
    session::{Overlay, Session, Status},
    theme::panels::{Panel, Panels, Side},
};

#[cfg(test)]
mod tests;

impl Session {
    /// The panels to draw at `side`, from the edge inwards: at the left and right those of
    /// the window, at the top and bottom those of the open chat. [`Panel::Status`] is apart
    /// ([`Self::status_shown`]).
    ///
    /// A hidden panel is there while it has what was just asked for: the chat list for a
    /// forum's topics, the header for what to do with selected messages.
    pub fn panels_at(&self, panels: &Panels, side: Side) -> Vec<Panel> {
        let topics = self.sidebar.forum_chat_id.is_some();
        let shown = |panel: Panel| match panel {
            Panel::Folders => panels.get(panel).visible && !topics,
            Panel::Chats => panels.get(panel).visible || topics,
            Panel::Info => !matches!(self.overlay, Overlay::None),
            Panel::Header => panels.get(panel).visible || !self.timeline.selected.is_empty(),
            Panel::Pinned | Panel::Composer => panels.get(panel).visible,
            Panel::Status => false,
        };
        panels.at(side, shown)
    }

    /// The status bar's line; of a hidden status bar only what went wrong.
    pub fn status_shown(&self, panels: &Panels) -> Option<&Status> {
        let visible = panels.get(Panel::Status).visible;
        self.status.as_ref().filter(|s| visible || s.is_error)
    }
}
