//! Which panels are drawn now, where the theme has them, runtime splitter widths,
//! and adaptive narrow-window navigation (`docs/TDESKTOP_UI_SPEC.md`).

use std::collections::HashMap;

use crate::{
    session::{Overlay, Session, Status},
    theme::panels::{InfoMode, Panel, Panels, Side, StatusPlace, StatusStyle},
};

#[cfg(test)]
mod tests;

/// Window width below which GUIs switch from side-by-side columns to a single-pane
/// adaptive stack (`columnMinimalWidthMain` 380px + compact sidebar 260px).
pub const NARROW_THRESHOLD: f32 = 640.0;

/// Which pane is visible while the window is narrower than [`NARROW_THRESHOLD`].
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NarrowPane {
    /// Showing the folders rail and chat list.
    #[default]
    Sidebar,
    /// Showing the open chat (and any profile/info column on top of it).
    Chat,
}

/// Runtime layout overrides seeded from `theme.toml` and updated by drag splitters
/// and narrow-window navigation.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PanelLayout {
    /// Runtime width overrides (logical pixels) set by interactive drag splitters.
    pub widths: HashMap<Panel, f32>,
    /// Active single-pane view when the window is below [`NARROW_THRESHOLD`].
    pub narrow_pane: NarrowPane,
}

/// Min/max width bounds in logical pixels for resizable side panels, matching
/// `docs/TDESKTOP_UI_SPEC.md` (`columnMaximalWidthLeft = 540px`,
/// `columnMinimalWidthThird = 292px`).
pub const fn panel_width_bounds(panel: Panel) -> Option<(f32, f32)> {
    match panel {
        Panel::Folders => Some((48.0, 140.0)),
        Panel::Chats => Some((220.0, 540.0)),
        Panel::Info => Some((292.0, 540.0)),
        Panel::Header | Panel::Pinned | Panel::Composer | Panel::Status => None,
    }
}

impl PanelLayout {
    /// Stores a clamped runtime width override for a resizable side panel.
    pub fn set_width(&mut self, panel: Panel, width: f32) {
        if let Some((min, max)) = panel_width_bounds(panel)
            && width.is_finite()
        {
            self.widths.insert(panel, width.clamp(min, max));
        }
    }

    /// Clears all runtime width overrides, restoring `theme.toml` defaults.
    pub fn reset_widths(&mut self) {
        self.widths.clear();
    }
}

/// Where a floating notice is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToastAt {
    /// Over the last messages of the open chat, for it must not cover what is written.
    Messages,
    /// At the bottom of the window: no messages are in view.
    Window,
    /// In the middle of the window, over everything.
    Middle,
}

impl Session {
    /// Effective width of `panel` in logical pixels: runtime splitter override when set,
    /// otherwise `theme.toml`'s `[panels.<name>] size`.
    pub fn panel_width(&self, panels: &Panels, panel: Panel) -> f32 {
        self.layout
            .widths
            .get(&panel)
            .copied()
            .unwrap_or_else(|| panels.get(panel).size)
    }

    /// Whether a window of `window_width` logical pixels should use adaptive narrow mode.
    pub fn is_narrow(&self, window_width: f32) -> bool {
        window_width > 0.0 && window_width < NARROW_THRESHOLD
    }

    /// Whether the chat pane should be rendered at `window_width`.
    pub fn show_chat_pane(&self, window_width: f32) -> bool {
        !self.is_narrow(window_width) || self.layout.narrow_pane == NarrowPane::Chat
    }

    /// Whether the chat header should show a Back button to return to the sidebar in narrow mode.
    pub fn show_narrow_back(&self, window_width: f32) -> bool {
        self.is_narrow(window_width) && self.layout.narrow_pane == NarrowPane::Chat
    }

    /// Like [`Self::panels_at`], filtered for adaptive narrow-window mode when
    /// `window_width < NARROW_THRESHOLD`.
    pub fn adaptive_panels_at(&self, panels: &Panels, side: Side, window_width: f32) -> Vec<Panel> {
        let base = self.panels_at(panels, side);
        if !self.is_narrow(window_width) {
            return base;
        }
        match self.layout.narrow_pane {
            NarrowPane::Sidebar => base
                .into_iter()
                .filter(|p| matches!(p, Panel::Folders | Panel::Chats))
                .collect(),
            NarrowPane::Chat => base
                .into_iter()
                .filter(|p| matches!(p, Panel::Info))
                .collect(),
        }
    }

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
            _ if self.main_menu_slides() => false,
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
    /// in the [`Panel::Info`] side column, which there is none of until somebody is signed in.
    pub fn modal_overlay(&self, panels: &Panels) -> bool {
        (panels.info_mode == InfoMode::Modal || !self.auth.is_ready())
            && !matches!(self.overlay, Overlay::None | Overlay::Profile { .. })
            && !self.main_menu_slides()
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

    /// The floating notice (only when `[panels.status] style = "toast"`), and where it is in a
    /// window that wide.
    pub fn status_toast(&self, panels: &Panels, window_width: f32) -> Option<(ToastAt, &Status)> {
        if panels.status_style != StatusStyle::Toast {
            return None;
        }
        let visible = panels.get(Panel::Status).visible;
        let status = self.status.as_ref().filter(|s| visible || s.is_error)?;
        let messages_shown = self.auth.is_ready()
            && self.open_chat_id() != 0
            && self.show_chat_pane(window_width)
            && !self.modal_overlay(panels);
        let at = if panels.status_place == StatusPlace::Middle {
            ToastAt::Middle
        } else if messages_shown {
            ToastAt::Messages
        } else {
            ToastAt::Window
        };
        Some((at, status))
    }
}
