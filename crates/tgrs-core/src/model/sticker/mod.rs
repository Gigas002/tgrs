use super::message::MediaFile;
use tgrs_i18n::t;

/// A sticker that can be sent.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StickerEntry {
    /// The sticker's id.
    pub id: i64,
    /// The sticker's file, sent by its id.
    pub file_id: i32,
    /// Width in pixels.
    pub width: i32,
    /// Height in pixels.
    pub height: i32,
    /// The emoji the sticker stands for.
    pub emoji: String,
    /// A still image to show for it: its thumbnail, or a WEBP sticker itself.
    pub preview: Option<MediaFile>,
    /// The WEBP sticker itself, used when its thumbnail cannot be decoded.
    pub preview_fallback: Option<MediaFile>,
    /// The sticker itself, if it is animated or a video.
    pub moving: Option<MediaFile>,
}

/// A set of stickers, or the recently sent ones.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StickerSetEntry {
    /// [`Self::RECENT`] for the recently sent stickers.
    pub id: i64,
    /// The set's title.
    pub title: String,
    /// Empty until the set is loaded (see [`Self::is_loaded`]).
    pub stickers: Vec<StickerEntry>,
    /// How many stickers the set has.
    pub size: usize,
}

impl StickerSetEntry {
    /// The id of the recently sent stickers, which aren't a real set.
    pub const RECENT: i64 = 0;

    /// The recently sent stickers.
    pub fn recent(stickers: Vec<StickerEntry>) -> Self {
        Self {
            id: Self::RECENT,
            title: t!("sticker-recent").to_owned(),
            size: stickers.len(),
            stickers,
        }
    }

    /// Whether all its stickers are loaded.
    pub fn is_loaded(&self) -> bool {
        self.stickers.len() >= self.size
    }
}
