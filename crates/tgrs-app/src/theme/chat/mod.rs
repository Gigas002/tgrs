//! `[chat]`: what the chats show.

use super::{MAX_SIZE, reader::Reader};

#[cfg(test)]
mod tests;

/// `[chat]`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Chat {
    /// Pictures of people and chats.
    pub avatars: bool,
    /// Less space around things.
    pub compact: bool,
    /// The widest a picture in a message gets, in logical pixels.
    pub media_max_width: f32,
    /// Subtle tails / sharpened corner on the last bubble of a group.
    pub bubble_tails: bool,
    /// Consecutive messages from one sender within this many seconds group together (0 = off).
    pub group_window_secs: i32,
}

impl Default for Chat {
    fn default() -> Self {
        Self {
            avatars: true,
            compact: false,
            media_max_width: 340.0,
            bubble_tails: true,
            group_window_secs: 600,
        }
    }
}

impl Chat {
    /// Lays `[chat]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[chat] {name}");
            match name.as_str() {
                "avatars" => self.avatars = reader.flag(&entry, value).unwrap_or(self.avatars),
                "compact" => self.compact = reader.flag(&entry, value).unwrap_or(self.compact),
                "media_max_width" => {
                    let width = reader.number(&entry, value, 120.0, MAX_SIZE);
                    self.media_max_width = width.unwrap_or(self.media_max_width);
                }
                "bubble_tails" => {
                    self.bubble_tails = reader.flag(&entry, value).unwrap_or(self.bubble_tails);
                }
                "group_window_secs" => match value.as_integer().and_then(|n| i32::try_from(n).ok())
                {
                    Some(secs) if (0..=3600).contains(&secs) => self.group_window_secs = secs,
                    _ => reader.skip(&entry, "must be a whole number from 0 to 3600"),
                },
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
