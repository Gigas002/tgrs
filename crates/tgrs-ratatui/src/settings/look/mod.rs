//! How the TUI looks: the terminal's own part of `theme.toml`, and what it shares with the
//! other frontends.

use std::{path::Path, sync::Arc};

use tgrs_app::theme::{
    self as shared,
    buttons::{Button, Buttons},
    panels::{Panels, Side},
    watch::Change,
};

use super::theme::{self, Theme};
use crate::config::theme::{self as file, Listed, Panes, ThemeFile};

#[cfg(test)]
mod tests;

/// Something on the title bar or the status bar.
#[derive(Debug, Clone, PartialEq)]
pub enum BarItem {
    /// `program`: tgrs and its version.
    Program,
    /// `account`: who is signed in.
    Account,
    /// `chat`: the open chat's name.
    Chat,
    /// `folder`: the folder the chat list shows.
    Folder,
    /// `unread`: how many messages are unread.
    Unread,
    /// `hints`: the keys worth knowing where the focus is.
    Hints,
    /// A button of `[buttons]`.
    Button(Button),
}

impl BarItem {
    fn from_name(name: &str) -> Option<Self> {
        Some(match name {
            "program" => Self::Program,
            "account" => Self::Account,
            "chat" => Self::Chat,
            "folder" => Self::Folder,
            "unread" => Self::Unread,
            "hints" => Self::Hints,
            _ => return None,
        })
    }

    /// The `[left, right]` of the bar `[ui.<name>]`, with `buttons` as the theme has them.
    fn list(
        name: &str,
        listed: &Listed,
        buttons: &Buttons,
        warnings: &mut Vec<String>,
    ) -> [Vec<Self>; 2] {
        let mut list = |side: &str, names: &[String]| {
            let mut items = Vec::new();
            for item in names {
                let button = buttons.get(item);
                match (Self::from_name(item), button) {
                    (Some(item), _) => items.push(item),
                    (None, Some(button)) if button.text.is_some() => {
                        items.push(Self::Button(button.clone()));
                    }
                    (None, button) => warnings.push(format!(
                        "[ui.{name}] {side}: {item:?} {} and was ignored",
                        if button.is_some() {
                            "has no text, and a terminal draws no icons"
                        } else {
                            "is unknown"
                        }
                    )),
                }
            }
            items
        };
        [list("left", &listed.left), list("right", &listed.right)]
    }
}

/// Everything `theme.toml` says that a terminal can show.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    /// `[highlight]`, `[ui.border]` and `[ui.indicator]`.
    pub theme: Theme,
    /// `[panels]`: where the chat list, the composer and the status bar are.
    pub panels: Panels,
    /// `[ui.panes]`: how big the panes are.
    pub panes: Panes,
    /// `[ui.title_bar]`: where it is; `None` for hidden.
    pub title_bar: Option<Side>,
    /// What is at the left and at the right of the title bar.
    pub title_items: [Vec<BarItem>; 2],
    /// The same of the status bar.
    pub status_items: [Vec<BarItem>; 2],
    /// Seconds between two messages of one sender group at most (`[chat] group_window_secs`).
    pub group_window_secs: i32,
    /// `[sounds]` from `theme.toml`.
    pub sounds: shared::sounds::Sounds,
}

impl Look {
    /// The look of `file`, the terminal's part of a `theme.toml`, and of `shared`, the part
    /// for every frontend. Problems are added to `warnings`, and the entries ignored.
    pub fn resolve(file: &ThemeFile, shared: &shared::Theme, warnings: &mut Vec<String>) -> Self {
        let bar = file.title_bar();
        let buttons = &shared.buttons;
        Self {
            theme: theme::resolve(file, warnings),
            panels: shared.panels.clone(),
            panes: *file.panes(),
            title_bar: bar.visible.then_some(bar.side),
            title_items: BarItem::list("title_bar", &bar.listed, buttons, warnings),
            status_items: BarItem::list("status_bar", file.status_bar(), buttons, warnings),
            group_window_secs: shared.chat.group_window_secs,
            sounds: shared.sounds.clone(),
        }
    }
}

/// What became of a `theme.toml` that was saved.
#[derive(Debug, Clone, PartialEq)]
pub struct Restyled {
    /// The new look; `None` if the file can't be used.
    pub look: Option<Arc<Look>>,
    /// The part for every frontend, with the terminal's warnings.
    pub change: Change,
}

impl Restyled {
    /// Reads the terminal's part of the `file` that has the `change`.
    pub fn new(change: Change, file: &Path) -> Self {
        let (mut shared, mut warnings) = match change {
            Change::Theme(shared, warnings) => (shared, warnings),
            change => return Self { look: None, change },
        };
        let (own, skipped) = match file::load(file) {
            Ok(own) => own.unwrap_or_default(),
            // It was saved again meanwhile
            Err(error) => {
                let change = Change::Broken(error.to_string());
                return Self { look: None, change };
            }
        };
        warnings.extend(skipped);
        let look = Look::resolve(&own, &shared, &mut warnings);
        // The terminal's previews are as wide as its cells allow
        shared.chat.media_max_width = f32::INFINITY;
        Self {
            look: Some(Arc::new(look)),
            change: Change::Theme(shared, warnings),
        }
    }
}
