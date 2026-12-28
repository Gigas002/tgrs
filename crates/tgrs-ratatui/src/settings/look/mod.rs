//! How the TUI looks: the terminal's own part of `theme.toml`, and what it shares with the
//! other frontends.

use tgrs_app::theme::{self as shared, panels::Panels};

use super::theme::{self, Theme};
use crate::config::theme::{Panes, ThemeFile, TitleBar};

/// Everything `theme.toml` says that a terminal can show.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// `[highlight]`, `[ui.border]` and `[ui.indicator]`.
    pub theme: Theme,
    /// `[panels]`: where the chat list, the composer and the status bar are.
    pub panels: Panels,
    /// `[ui.panes]`: how big the panes are.
    pub panes: Panes,
    /// `[ui.title_bar]`.
    pub title_bar: TitleBar,
}

impl Look {
    /// The look of `file`, the terminal's part of a `theme.toml`, and of `shared`, the part
    /// for every frontend. Problems are added to `warnings`, and the entries ignored.
    pub fn resolve(file: &ThemeFile, shared: &shared::Theme, warnings: &mut Vec<String>) -> Self {
        Self {
            theme: theme::resolve(file, warnings),
            panels: shared.panels.clone(),
            panes: *file.panes(),
            title_bar: *file.title_bar(),
        }
    }
}
