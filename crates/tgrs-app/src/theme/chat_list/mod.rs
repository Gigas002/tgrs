//! `[chat_list]`: what the rows of the chat list tell.

use super::reader::Reader;

#[cfg(test)]
mod tests;

/// The fewest and the most letters of a last message.
const SNIPPETS: (f32, f32) = (8.0, 400.0);

/// `[chat_list]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChatList {
    /// An icon before the names of groups, channels and bots.
    pub kinds: bool,
    /// Who wrote the last message of a group.
    pub authors: bool,
    /// How a last message without a text is told.
    pub media: Media,
    /// The most letters of a last message.
    pub snippet: usize,
    /// Where the archive is.
    pub archive: Archive,
}

/// Where the archive is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Archive {
    /// Among the folders.
    #[default]
    Folder,
    /// A row over the chats, as long as there is something in it.
    Row,
}

const ARCHIVES: [(&str, Archive); 2] = [("folder", Archive::Folder), ("row", Archive::Row)];

/// How a photo, a video and the like is told.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Media {
    /// `📷 Photo` and its caption.
    #[default]
    Emoji,
    /// `Photo` in a color of its own, and then its caption.
    Colored,
    /// The same with a small picture or an icon before it; a picture stands for the word if there
    /// is a caption.
    Pictures,
}

const MEDIA: [(&str, Media); 3] = [
    ("emoji", Media::Emoji),
    ("colored", Media::Colored),
    ("pictures", Media::Pictures),
];

impl Default for ChatList {
    fn default() -> Self {
        Self {
            kinds: false,
            authors: false,
            media: Media::default(),
            snippet: 32,
            archive: Archive::default(),
        }
    }
}

impl ChatList {
    /// Lays `[chat_list]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[chat_list] {name}");
            match name.as_str() {
                "kinds" => self.kinds = reader.flag(&entry, value).unwrap_or(self.kinds),
                "authors" => self.authors = reader.flag(&entry, value).unwrap_or(self.authors),
                "media" => {
                    self.media = reader.choice(&entry, value, &MEDIA).unwrap_or(self.media);
                }
                "snippet" => {
                    if let Some(letters) = reader.number(&entry, value, SNIPPETS.0, SNIPPETS.1) {
                        self.snippet = letters as usize;
                    }
                }
                "archive" => {
                    let archive = reader.choice(&entry, value, &ARCHIVES);
                    self.archive = archive.unwrap_or(self.archive);
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
