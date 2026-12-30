//! A file explorer (ratatui-explorer) in the theme's look: the folder's path above the
//! entries, their count below, and keys as plain [`Key`]s.

use std::{io, path::PathBuf};

use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::Modifier,
    text::{Line, Span},
    widgets::{Block, Borders, FrameExt as _, HighlightSpacing},
};
use ratatui_explorer::{FileExplorer, FileExplorerBuilder, Input};

use crate::tokens::{groups::HighlightGroup, theme::Theme};

/// What a key does in the explorer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    /// The previous entry, from the first to the last.
    Up,
    /// The next entry, from the last to the first.
    Down,
    /// The first entry.
    Home,
    /// The last entry.
    End,
    /// 12 entries up.
    PageUp,
    /// 12 entries down.
    PageDown,
    /// The parent folder.
    Left,
    /// Into the folder selected.
    Right,
    /// Show or hide hidden files.
    ToggleHidden,
}

/// The entry selected.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Its name; folders end in `/`.
    pub name: String,
    /// Its path.
    pub path: PathBuf,
    /// Whether it is a folder.
    pub is_dir: bool,
}

/// A file explorer, starting in a folder.
pub struct Explorer {
    inner: FileExplorer,
    entries_label: fn(usize) -> String,
}

impl Explorer {
    /// An explorer in `dir`, falling back to the working directory, temp directory,
    /// or filesystem root when `dir` cannot be read.
    ///
    /// `entries_label` says how many entries a folder has.
    ///
    /// # Errors
    ///
    /// None of the candidate folders can be read.
    pub fn new(
        dir: PathBuf,
        theme: &Theme,
        entries_label: fn(usize) -> String,
    ) -> io::Result<Self> {
        let mut candidates = vec![dir];
        if let Ok(cwd) = std::env::current_dir() {
            candidates.push(cwd);
        }
        candidates.push(std::env::temp_dir());
        #[cfg(unix)]
        candidates.push(PathBuf::from("/"));

        let mut last_err = None;
        for candidate in candidates {
            match FileExplorerBuilder::default()
                .working_dir(candidate)
                .theme(look(theme, entries_label))
                .build()
            {
                Ok(inner) => {
                    return Ok(Self {
                        inner,
                        entries_label,
                    });
                }
                Err(err) => last_err = Some(err),
            }
        }
        Err(last_err.unwrap_or_else(|| io::Error::other("no readable starting directory")))
    }

    /// Takes the look of `theme`.
    pub fn set_theme(&mut self, theme: &Theme) {
        self.inner.set_theme(look(theme, self.entries_label));
    }

    /// Goes to `dir`.
    ///
    /// # Errors
    ///
    /// `dir` can't be read; the explorer stays where it was.
    pub fn set_cwd(&mut self, dir: PathBuf) -> io::Result<()> {
        self.inner.set_cwd(dir)
    }

    /// The entry selected.
    pub fn current(&self) -> Entry {
        let file = self.inner.current();
        Entry {
            name: file.name.clone(),
            path: file.path.clone(),
            is_dir: file.is_dir,
        }
    }

    /// Does what `key` does.
    ///
    /// # Errors
    ///
    /// The folder it goes to can't be read; the explorer stays where it was.
    pub fn handle(&mut self, key: Key) -> io::Result<()> {
        self.inner.handle(match key {
            Key::Up => Input::Up,
            Key::Down => Input::Down,
            Key::Home => Input::Home,
            Key::End => Input::End,
            Key::PageUp => Input::PageUp,
            Key::PageDown => Input::PageDown,
            Key::Left => Input::Left,
            Key::Right => Input::Right,
            Key::ToggleHidden => Input::ToggleShowHidden,
        })
    }

    /// Draws it in `area`.
    pub fn render(&self, frame: &mut Frame<'_>, area: Rect) {
        frame.render_widget_ref(self.inner.widget(), area);
    }
}

/// The explorer's look from `theme`; `entries_label` says how many entries there are.
fn look(theme: &Theme, entries_label: fn(usize) -> String) -> ratatui_explorer::Theme {
    let base = theme.style(HighlightGroup::Normal);
    let label = theme.style(HighlightGroup::Timestamp);
    let selected = theme.style(HighlightGroup::SelectedRow);
    ratatui_explorer::Theme::new()
        .with_block(
            Block::new()
                .borders(Borders::ALL)
                .border_style(theme.style(HighlightGroup::FocusedPaneBorder))
                .style(base),
        )
        .with_title_top(move |explorer: &FileExplorer| {
            Line::from(vec![Span::styled(
                explorer.cwd().display().to_string(),
                label,
            )])
        })
        .with_title_bottom(move |explorer: &FileExplorer| {
            let entries = explorer.files().len();
            Line::from(vec![Span::styled(entries_label(entries), label)])
                .alignment(Alignment::Right)
        })
        .with_style(base)
        .with_item_style(theme.style(HighlightGroup::MessageBody))
        .with_dir_style(theme.style(HighlightGroup::ReplyTargetBorder))
        .with_highlight_item_style(selected)
        .with_highlight_dir_style(selected.add_modifier(Modifier::BOLD))
        .with_highlight_symbol("> ")
        .with_highlight_spacing(HighlightSpacing::Always)
}

#[cfg(test)]
mod tests;
