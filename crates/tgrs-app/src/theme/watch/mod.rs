//! Tells a frontend when `theme.toml` changed. It looks at the file once a second instead
//! of asking the system: that also works for a file that appears later, that an editor
//! replaces, or that is a link into another directory.

use std::{
    fs,
    path::{Path, PathBuf},
    thread,
    time::{Duration, SystemTime},
};

use super::{Theme, load};

#[cfg(test)]
mod tests;

/// How long a change waits to be seen, at most.
const INTERVAL: Duration = Duration::from_secs(1);

/// What a changed file holds.
#[derive(Debug, Clone, PartialEq)]
pub enum Change {
    /// A theme, with a warning for each entry skipped. Night, if the file is gone.
    Theme(Box<Theme>, Vec<String>),
    /// Nothing that can be used, and why: the theme stays as it is.
    Broken(String),
}

/// A `theme.toml` and what it was like when it was last looked at.
#[derive(Debug)]
pub struct Watch {
    path: PathBuf,
    home: PathBuf,
    seen: Option<(Option<SystemTime>, u64)>,
}

impl Watch {
    /// Watches the file at `path`, as it is now; `~` in it is `home`.
    pub fn new(path: PathBuf, home: PathBuf) -> Self {
        let seen = stamp(&path);
        Self { path, home, seen }
    }

    /// What the file holds, if it changed since the last look.
    pub fn look(&mut self) -> Option<Change> {
        let now = stamp(&self.path);
        if now == self.seen {
            return None;
        }
        self.seen = now;
        Some(match load(&self.path, &self.home) {
            Ok(Some((theme, warnings))) => Change::Theme(Box::new(theme), warnings),
            Ok(None) => Change::Theme(Box::default(), Vec::new()),
            Err(error) => Change::Broken(error.to_string()),
        })
    }

    /// Gives every change to `tell` from a thread of its own, until that returns `false`.
    ///
    /// # Errors
    /// If the system has no thread left.
    pub fn start(
        mut self,
        mut tell: impl FnMut(Change) -> bool + Send + 'static,
    ) -> std::io::Result<()> {
        let watch = move || {
            loop {
                thread::sleep(INTERVAL);
                if let Some(change) = self.look()
                    && !tell(change)
                {
                    return;
                }
            }
        };
        thread::Builder::new()
            .name("tgrs-theme".into())
            .spawn(watch)
            .map(drop)
    }
}

/// When the file last changed and its size; `None` without a file.
fn stamp(path: &Path) -> Option<(Option<SystemTime>, u64)> {
    let file = fs::metadata(path).ok()?;
    Some((file.modified().ok(), file.len()))
}
