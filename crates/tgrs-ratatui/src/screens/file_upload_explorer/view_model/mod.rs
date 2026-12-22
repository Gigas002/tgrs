//! What the file explorer shows around the files: the title, what is selected, and the keys.

use super::FileUploadExplorer;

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
    let kind = if current.is_dir { "dir" } else { "file" };
    Some(ExplorerVm {
        title: "File Upload".to_owned(),
        selected: format!("Selected: {} ({kind})", current.name),
        hint: match screen.attached.len() {
            0 => "Enter=upload  a=attach more  Esc/q=cancel".to_owned(),
            n => format!("Enter=upload with the {n} attached  a=attach more  Esc/q=close"),
        },
    })
}

#[cfg(test)]
mod tests;
