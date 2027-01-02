//! Which files the views need on disk (avatars, previews, link thumbnails, stickers,
//! animations), which were asked for, and where the ready ones are.

use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
};

/// The media files of the session.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MediaState {
    /// Downloaded files: file id to local path.
    pub files: HashMap<i32, PathBuf>,
    /// Files asked for and not ready yet (or ready).
    pub requested: HashSet<i32>,
    /// Bumped when a file becomes ready, for views that memoize on it.
    pub revision: u64,
}

impl MediaState {
    /// Records `file_id` as asked for; `false` when it already was (or is ready).
    pub fn request(&mut self, file_id: i32) -> bool {
        !self.files.contains_key(&file_id) && self.requested.insert(file_id)
    }

    /// Whether `file_id` was asked for already, ready or not.
    pub fn is_requested(&self, file_id: i32) -> bool {
        self.requested.contains(&file_id) || self.files.contains_key(&file_id)
    }

    /// Records a downloaded file.
    pub fn ready(&mut self, file_id: i32, path: PathBuf) {
        self.requested.insert(file_id);
        self.files.insert(file_id, path);
        self.revision = self.revision.wrapping_add(1);
    }

    /// The local path of a ready file.
    pub fn path(&self, file_id: i32) -> Option<&PathBuf> {
        self.files.get(&file_id)
    }

    /// When more than `max` files are known, forgets all but those in `keep` (the avatars
    /// on screen); `true` when anything was forgotten.
    pub fn evict(&mut self, max: usize, keep: &HashSet<i32>) -> bool {
        if self.files.len() <= max {
            return false;
        }
        self.files.retain(|id, _| keep.contains(id));
        self.files.shrink_to_fit();
        self.requested.retain(|id| keep.contains(id));
        self.requested.shrink_to_fit();
        self.revision = self.revision.wrapping_add(1);
        true
    }
}

#[cfg(test)]
mod tests;
