//! Which panels are drawn now, where the theme has them.

use crate::{
    session::{Overlay, Session, Status},
    theme::panels::{InfoMode, Panel, Panels, Side, StatusStyle},
};

#[cfg(test)]
mod tests;

impl Session {
    /// The panels to draw at `side`, from the edge inwards: at the left and right those of
    /// the window, at the top and bottom those of the open chat. [`Panel::Status`] is apart
    /// ([`Self::status_shown`] / [`Self::status_toast`]).
    ///
    /// A hidden panel is there while it has what was just asked for: the chat list for a
    /// forum's topics, the header for what to do with selected messages. When `[panels.info]`
    /// is in [`InfoMode::Modal`], only [`Overlay::Profile`] opens in the side column; other
    /// overlays open in the centered modal layer ([`Self::modal_overlay`]).
    pub fn panels_at(&self, panels: &Panels, side: Side) -> Vec<Panel> {
        let topics = self.sidebar.forum_chat_id.is_some();
        let info_in_side = match (&self.overlay, panels.info_mode) {
            (Overlay::None, _) => false,
            (_, InfoMode::Panel) => true,
            (Overlay::Profile { .. }, InfoMode::Modal) => true,
            (_, InfoMode::Modal) => false,
        };
        let shown = |panel: Panel| match panel {
            Panel::Folders => panels.get(panel).visible && !topics,
            Panel::Chats => panels.get(panel).visible || topics,
            Panel::Info => info_in_side,
            Panel::Header => panels.get(panel).visible || !self.timeline.selected.is_empty(),
            Panel::Pinned | Panel::Composer => panels.get(panel).visible,
            Panel::Status => false,
        };
        panels.at(side, shown)
    }

    /// Whether the active overlay should render in a centered dimmed modal layer rather than
    /// in the [`Panel::Info`] side column.
    pub fn modal_overlay(&self, panels: &Panels) -> bool {
        panels.info_mode == InfoMode::Modal
            && !matches!(self.overlay, Overlay::None | Overlay::Profile { .. })
    }

    /// The status bar's line (only when `[panels.status] style = "bar"`); of a hidden status
    /// bar only what went wrong.
    pub fn status_shown(&self, panels: &Panels) -> Option<&Status> {
        if panels.status_style != StatusStyle::Bar {
            return None;
        }
        let visible = panels.get(Panel::Status).visible;
        self.status.as_ref().filter(|s| visible || s.is_error)
    }

    /// The floating toast notice (only when `[panels.status] style = "toast"`).
    pub fn status_toast(&self, panels: &Panels) -> Option<&Status> {
        if panels.status_style != StatusStyle::Toast {
            return None;
        }
        let visible = panels.get(Panel::Status).visible;
        self.status.as_ref().filter(|s| visible || s.is_error)
    }
}
