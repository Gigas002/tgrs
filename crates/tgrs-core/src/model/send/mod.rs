//! Sending options, message destinations, and album grouping rules.

use std::path::Path;

use super::topic::MessageTopicRef;

/// Most files in one album.
pub const ALBUM_SIZE: usize = 10;

/// How attached files are sent.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SendAs {
    /// Every file as a document, without compression.
    #[default]
    Files,
    /// Images as Telegram photos (compressed, previewed); other files as documents.
    Photos,
}

/// A quoted text excerpt attached to a reply.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TextQuote {
    /// Quoted excerpt from the replied-to message.
    pub text: String,
    /// UTF-16 code-unit offset of `text` inside the replied-to message (`0` if unspecified).
    pub position: i32,
}

/// Options when forwarding messages to another chat.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ForwardOptions {
    /// Forward without the original sender header (`drop_author` / `send_copy`).
    pub send_copy: bool,
    /// Strip captions from forwarded media messages.
    pub drop_captions: bool,
    /// Target forum topic, if forwarding into a forum supergroup.
    pub topic: Option<MessageTopicRef>,
    /// Optional comment text sent alongside the forwarded messages.
    pub comment: Option<String>,
}

/// Options when pinning a message.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PinOptions {
    /// Pin without notifying chat members.
    pub silent: bool,
    /// Pin only for yourself in private chats.
    pub only_for_self: bool,
}

/// Where and how a message is sent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Destination {
    /// The chat.
    pub chat_id: i64,
    /// The topic of a forum.
    pub topic: Option<MessageTopicRef>,
    /// The message being replied to.
    pub reply_to: Option<i64>,
    /// Optional quoted excerpt from the replied-to message.
    pub reply_quote: Option<TextQuote>,
    /// Send without notifying the recipient.
    pub silent: bool,
}

/// Whether `path` is a photo Telegram accepts as one: JPEG, PNG or WebP.
/// Animated formats (GIF) and other files are sent as documents instead.
pub fn is_photo(path: impl AsRef<Path>) -> bool {
    let Some(ext) = path.as_ref().extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "jpg" | "jpeg" | "png" | "webp"
    )
}

/// `paths` in albums of at most [`ALBUM_SIZE`], sized evenly so that none
/// is left with a single file when it can be avoided: 11 files are 6 and 5.
pub fn album_groups(paths: &[String]) -> Vec<&[String]> {
    if paths.is_empty() {
        return Vec::new();
    }
    let albums = paths.len().div_ceil(ALBUM_SIZE);
    let size = paths.len().div_ceil(albums);
    paths.chunks(size).collect()
}

/// `paths` in the albums they are sent in, each sized by [`album_groups`].
/// An album can't mix photos with documents: with [`SendAs::Photos`], the
/// images come first in albums of their own, then the other files.
pub fn send_groups(paths: &[String], send_as: SendAs) -> Vec<Vec<String>> {
    let (photos, files): (Vec<String>, Vec<String>) = match send_as {
        SendAs::Files => (Vec::new(), paths.to_vec()),
        SendAs::Photos => paths.iter().cloned().partition(|path| is_photo(path)),
    };
    album_groups(&photos)
        .into_iter()
        .chain(album_groups(&files))
        .map(<[String]>::to_vec)
        .collect()
}

#[cfg(test)]
mod tests;
