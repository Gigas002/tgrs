//! What the file explorer shows around the files: the title, what is selected, and the keys.

use super::FileUploadExplorer;
use tgrs_core::t;

/// The file explorer's frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExplorerVm {
    /// The frame's title.
    pub title: String,
    /// The file or directory under the cursor.
    pub selected: String,
    /// The keys.
    pub hint: String,
}

/// What `screen` shows: None while it's closed.
pub fn build(screen: &FileUploadExplorer) -> Option<ExplorerVm> {
    if !screen.visible {
        return None;
    }
    let current = screen.explorer.current();
    let kind = if current.is_dir {
        t!("tui-explorer-dir")
    } else {
        t!("tui-explorer-file")
    };
    Some(ExplorerVm {
        title: t!("tui-explorer-title").to_owned(),
        selected: t!("tui-explorer-selected", name = current.name, kind = kind),
        hint: match screen.attached.len() {
            0 => t!("tui-explorer-hint").to_owned(),
            n => t!("tui-explorer-hint-attached", count = n),
        },
    })
}

#[cfg(test)]
mod tests;
