//! Conversions for stickers and sticker sets.

use tdlib_rs::enums::StickerFormat;
use tdlib_rs::types::{Sticker, StickerSet, StickerSetInfo};
use tgrs_core::model::{StickerEntry, StickerSetEntry};

use super::message::{media_file_from_td, still_thumbnail};

/// Converts a TDLib [`Sticker`] into [`StickerEntry`].
pub fn sticker_entry_from_td(sticker: &Sticker) -> StickerEntry {
    let thumbnail = still_thumbnail(sticker.thumbnail.as_ref());
    let sticker_file =
        matches!(sticker.format, StickerFormat::Webp).then(|| media_file_from_td(&sticker.sticker));
    let preview = thumbnail.clone().or_else(|| sticker_file.clone());
    let preview_fallback = match (&thumbnail, &sticker_file) {
        (Some(thumbnail), Some(sticker_file)) if thumbnail.id != sticker_file.id => {
            Some(sticker_file.clone())
        }
        _ => None,
    };
    StickerEntry {
        id: sticker.id,
        file_id: sticker.sticker.id,
        width: sticker.width,
        height: sticker.height,
        emoji: sticker.emoji.clone(),
        preview,
        preview_fallback,
        moving: (sticker.format != StickerFormat::Webp)
            .then(|| media_file_from_td(&sticker.sticker)),
    }
}

/// Converts a TDLib [`StickerSetInfo`] (header only, without stickers) into [`StickerSetEntry`].
pub fn sticker_set_info_from_td(set: &StickerSetInfo) -> StickerSetEntry {
    StickerSetEntry {
        id: set.id,
        title: set.title.clone(),
        stickers: Vec::new(),
        size: usize::try_from(set.size).unwrap_or(0),
    }
}

/// Converts a full TDLib [`StickerSet`] into [`StickerSetEntry`].
pub fn sticker_set_from_td(set: &StickerSet) -> StickerSetEntry {
    StickerSetEntry {
        id: set.id,
        title: set.title.clone(),
        stickers: set.stickers.iter().map(sticker_entry_from_td).collect(),
        size: set.stickers.len(),
    }
}
