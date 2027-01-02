//! `[window]`: the window itself.

use super::reader::Reader;

#[cfg(test)]
mod tests;

/// `[window]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Window {
    /// What is around it.
    pub frame: Frame,
}

/// What is around the window: what it is moved, sized and closed with.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Frame {
    /// That of the desktop, as of other programs.
    #[default]
    System,
    /// A bar with buttons by tgrs, as in Telegram Desktop.
    Own,
}

const FRAMES: [(&str, Frame); 2] = [("system", Frame::System), ("own", Frame::Own)];

impl Window {
    /// Whether tgrs draws the frame. Never on macOS, where Telegram Desktop has that of the
    /// system too.
    pub fn is_framed_here(self) -> bool {
        self.frame == Frame::Own && !cfg!(target_os = "macos")
    }

    /// Lays `[window]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[window] {name}");
            match name.as_str() {
                "frame" => {
                    self.frame = reader.choice(&entry, value, &FRAMES).unwrap_or(self.frame);
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
