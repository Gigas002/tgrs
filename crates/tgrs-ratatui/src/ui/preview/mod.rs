//! Preview images (`media-preview` feature): the cache of previews shown in the chat,
//! drawn with the design system's image atom.

use std::collections::{HashMap, VecDeque};
use tgrs_i18n::t;

use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::Style,
    widgets::Paragraph,
};
use tgrs_core::model::MediaFile;
use tgrs_ratatui_ui::atoms::image::Image;

use crate::app::action::{Action, PreviewDecodedPayload, PreviewRequest};

/// Rows a preview takes under its message in the chat.
pub const CHAT_PREVIEW_ROWS: u16 = 8;
/// Widest a preview gets in the chat, in columns.
pub const CHAT_PREVIEW_COLUMNS: u16 = 40;
/// Previews kept decoded for the chat; older ones are decoded again when
/// scrolled back to.
const CHAT_CACHE_SIZE: usize = 32;

enum Entry {
    Loading,
    Loaded(Image),
    Failed,
}

/// Previews shown in the chat, keyed by file id: message ids repeat across
/// chats, file ids don't.
pub struct ChatPreviews {
    entries: HashMap<i32, Entry>,
    /// File ids from the least recently requested.
    order: VecDeque<i32>,
    /// Previews kept decoded at most.
    capacity: usize,
}

impl Default for ChatPreviews {
    fn default() -> Self {
        Self::with_capacity(CHAT_CACHE_SIZE)
    }
}

impl ChatPreviews {
    /// Keeps up to `capacity` previews decoded.
    pub fn with_capacity(capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            capacity,
        }
    }

    /// The action that loads the preview of `file`, unless it's loaded or
    /// already loading.
    pub fn request(&mut self, message_id: i64, file: &MediaFile) -> Option<Action> {
        if self.entries.contains_key(&file.id) {
            return None;
        }
        while self.order.len() >= self.capacity {
            if let Some(old) = self.order.pop_front() {
                self.entries.remove(&old);
            }
        }
        self.entries.insert(file.id, Entry::Loading);
        self.order.push_back(file.id);
        Some(Action::LoadPreview(PreviewRequest {
            message_id,
            file_id: file.id,
            path: file
                .downloaded_path()
                .filter(|p| std::path::Path::new(p).is_file())
                .map(str::to_owned),
        }))
    }

    /// Takes a decoded image, or forgets the request when it failed.
    pub fn decoded(&mut self, PreviewDecodedPayload { request, result }: PreviewDecodedPayload) {
        // Dropped from the cache meanwhile: it's requested again when shown
        if let Some(entry @ Entry::Loading) = self.entries.get_mut(&request.file_id) {
            *entry = match result {
                Ok(image) => Entry::Loaded(Image::new(image)),
                Err(e) => {
                    tracing::debug!("no chat preview for file {}: {e}", request.file_id);
                    Entry::Failed
                }
            };
        }
    }

    /// Draws the preview of `file_id` in `area` if it's loaded, centered
    /// vertically; false otherwise.
    pub fn draw_loaded(
        &mut self,
        frame: &mut Frame<'_>,
        file_id: i32,
        area: Rect,
        alignment: Alignment,
    ) -> bool {
        match self.entries.get_mut(&file_id) {
            Some(Entry::Loaded(image)) => {
                image.draw(frame, area, alignment, false);
                true
            }
            _ => false,
        }
    }

    /// Whether loading or decoding this file failed.
    pub fn is_failed(&self, file_id: i32) -> bool {
        matches!(self.entries.get(&file_id), Some(Entry::Failed))
    }

    /// Draws the preview of `file_id` in `area`, or a placeholder.
    pub fn draw(
        &mut self,
        frame: &mut Frame<'_>,
        file_id: i32,
        area: Rect,
        alignment: Alignment,
        placeholder_style: Style,
    ) {
        let placeholder = match self.entries.get_mut(&file_id) {
            Some(Entry::Loaded(image)) => return image.draw(frame, area, alignment, true),
            Some(Entry::Failed) => t!("tui-preview-no-preview"),
            Some(Entry::Loading) | None => t!("tui-preview-loading-preview"),
        };
        frame.render_widget(
            Paragraph::new(placeholder)
                .style(placeholder_style)
                .alignment(alignment),
            Rect::new(area.x, area.y, area.width, 1.min(area.height)),
        );
    }

    /// Whether the image of `file_id` is ready.
    #[cfg(test)]
    pub fn is_loaded(&self, file_id: i32) -> bool {
        matches!(self.entries.get(&file_id), Some(Entry::Loaded(_)))
    }

    /// How many images are cached.
    #[cfg(test)]
    pub fn cached(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests;
