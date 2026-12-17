//! Popup to pick a sticker to send: the sticker sets as tabs (the recent
//! stickers first) over a grid of their stickers, drawn as images with the
//! `media-preview` feature and as their emoji otherwise.
//!
//! ```text
//! ┌ Stickers ──────────────────────────────────────┐
//! │  Recent  ·  Cats  ·  Ferris                    │
//! │                                                │
//! │ ┌──────────┐                                   │
//! │ │    😀    │    😂          🐱                 │
//! │ └──────────┘                                   │
//! │                    😀  1/3                     │
//! └────────────────────────────────────────────────┘
//! ```

use std::{collections::HashSet, io, sync::Arc};

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{Frame, layout::Rect};
use tgrs_core::model::{StickerEntry, StickerSetEntry};
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    app::action::Action,
    app::context::AppContext,
    ui::component_traits::{Component, HandleFocus},
};

/// Columns a sticker takes in the grid, its frame included.
pub const CELL_WIDTH: u16 = 12;
/// Rows a sticker takes in the grid, its frame included.
pub const CELL_HEIGHT: u16 = 6;
/// Sticker images kept decoded: a few sets' worth.
#[cfg(feature = "media-preview")]
const PREVIEW_CACHE_SIZE: usize = 160;

/// Picks a sticker to send to the open chat.
pub struct StickerPicker {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    /// The sticker sets, kept between openings; None until first loaded.
    sets: Option<Vec<StickerSetEntry>>,
    /// The shown set.
    set_index: usize,
    /// The selected sticker of the shown set.
    selected: usize,
    /// The first grid row shown.
    scroll_row: usize,
    /// Stickers per grid row at the last draw.
    columns: usize,
    /// Geometry from the most recent draw, used to map clicks to tabs/cells.
    last_popup: Option<Rect>,
    last_tabs: Option<Rect>,
    last_grid: Option<Rect>,
    last_grid_left: u16,
    last_tab_ranges: Vec<(u16, u16, usize)>,
    /// Sets whose stickers were asked for since the picker opened.
    requested: HashSet<i64>,
    #[cfg(feature = "media-preview")]
    previews: crate::ui::preview::ChatPreviews,
}

impl StickerPicker {
    /// The sticker picker, closed, reading `app_context`.
    pub fn new(app_context: Arc<AppContext>) -> Self {
        StickerPicker {
            app_context,
            name: String::new(),
            action_tx: None,
            focused: false,
            sets: None,
            set_index: 0,
            selected: 0,
            scroll_row: 0,
            columns: 1,
            last_popup: None,
            last_tabs: None,
            last_grid: None,
            last_grid_left: 0,
            last_tab_ranges: Vec::new(),
            requested: HashSet::new(),
            #[cfg(feature = "media-preview")]
            previews: crate::ui::preview::ChatPreviews::with_capacity(PREVIEW_CACHE_SIZE),
        }
    }

    /// Sets the name it is known by in logs.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    fn send(&self, action: Action) {
        if let Some(tx) = self.action_tx.as_ref() {
            let _ = tx.send(action);
        }
    }

    fn current_set(&self) -> Option<&StickerSetEntry> {
        self.sets.as_ref()?.get(self.set_index)
    }

    fn stickers(&self) -> &[StickerEntry] {
        self.current_set().map_or(&[], |set| &set.stickers)
    }

    /// The selected sticker.
    pub fn selected_sticker(&self) -> Option<&StickerEntry> {
        self.stickers().get(self.selected)
    }

    /// Asks for the shown set's stickers unless they're loaded or asked for.
    fn load_current_set(&mut self) {
        let Some(set) = self.current_set() else {
            return;
        };
        let id = set.id;
        if !set.is_loaded() && self.requested.insert(id) {
            self.send(Action::LoadStickerSet(id));
        }
    }

    /// The new sets keep the stickers already loaded, except the recent ones,
    /// which change with each sticker sent. The shown set stays shown.
    fn merge_sets(&mut self, mut sets: Vec<StickerSetEntry>) {
        let shown = self.current_set().map(|set| set.id);
        if let Some(old) = self.sets.take() {
            for set in &mut sets {
                if let Some(loaded) = old.iter().find(|old| {
                    old.id == set.id && old.id != StickerSetEntry::RECENT && old.is_loaded()
                }) {
                    set.stickers = loaded.stickers.clone();
                    set.size = loaded.size;
                }
            }
        }
        let index = shown.and_then(|id| sets.iter().position(|set| set.id == id));
        if index != Some(self.set_index) {
            self.set_index = index.unwrap_or(0);
            self.selected = 0;
            self.scroll_row = 0;
        }
        self.sets = Some(sets);
        self.selected = self.selected.min(self.stickers().len().saturating_sub(1));
        self.load_current_set();
    }

    fn set_loaded(&mut self, set: StickerSetEntry) {
        self.requested.remove(&set.id);
        if let Some(old) = self
            .sets
            .as_mut()
            .and_then(|sets| sets.iter_mut().find(|old| old.id == set.id))
        {
            *old = set;
        }
    }

    /// Shows the set `step` sets away, going around.
    fn switch_set(&mut self, step: isize) {
        let len = self.sets.as_ref().map_or(0, Vec::len);
        if len == 0 {
            return;
        }
        let len = len as isize;
        self.set_index = (self.set_index as isize + step).rem_euclid(len) as usize;
        self.selected = 0;
        self.scroll_row = 0;
        self.load_current_set();
    }

    fn select_set(&mut self, index: usize) {
        if self.set_index == index || index >= self.sets.as_ref().map_or(0, Vec::len) {
            return;
        }
        self.set_index = index;
        self.selected = 0;
        self.scroll_row = 0;
        self.load_current_set();
    }

    /// Moves the selection `step` stickers, stopping at the ends.
    fn move_selection(&mut self, step: isize) {
        let len = self.stickers().len();
        if len == 0 {
            return;
        }
        let target = self.selected as isize + step;
        // A row up or down that doesn't exist: stay
        if !(0..len as isize).contains(&target) && step.unsigned_abs() > 1 {
            let last_row_start = (len - 1) / self.columns * self.columns;
            if step > 0 && self.selected < last_row_start {
                self.selected = len - 1;
            }
            return;
        }
        self.selected = target.clamp(0, len as isize - 1) as usize;
    }

    /// Closes the picker and sends the selected sticker.
    fn pick(&mut self) {
        let Some(sticker) = self.selected_sticker().cloned() else {
            return;
        };
        self.send(Action::HideStickerPicker);
        self.send(Action::SendSticker(sticker));
    }

    /// Keeps the selected sticker's row among the `rows` shown.
    fn scroll_to_selection(&mut self, rows: usize) {
        let row = self.selected / self.columns;
        if row < self.scroll_row {
            self.scroll_row = row;
        } else if rows > 0 && row >= self.scroll_row + rows {
            self.scroll_row = row + 1 - rows;
        }
    }

    /// Draws the image of the sticker at `index` in `inner`, asking for it to be loaded;
    /// false when it has none loaded yet.
    fn draw_image(&mut self, frame: &mut Frame<'_>, index: usize, inner: Rect) -> bool {
        #[cfg(feature = "media-preview")]
        if let Some(sticker) = self.stickers().get(index).cloned()
            && let Some(file) = sticker.preview.as_ref()
        {
            if self.previews.is_failed(file.id)
                && let Some(fallback) = sticker.preview_fallback.as_ref()
            {
                if let Some(action) = self.previews.request(0, fallback) {
                    self.send(action);
                }
                return self.previews.draw_loaded(
                    frame,
                    fallback.id,
                    inner,
                    ratatui::layout::Alignment::Center,
                );
            }
            if let Some(action) = self.previews.request(0, file) {
                self.send(action);
            }
            return self.previews.draw_loaded(
                frame,
                file.id,
                inner,
                ratatui::layout::Alignment::Center,
            );
        }
        #[cfg(not(feature = "media-preview"))]
        let _ = (frame, index, inner);
        false
    }

    /// The sticker sets, once loaded.
    #[cfg(test)]
    pub fn sets(&self) -> Option<&[StickerSetEntry]> {
        self.sets.as_deref()
    }
}

impl HandleFocus for StickerPicker {
    fn focus(&mut self) {
        self.focused = true;
    }

    fn unfocus(&mut self) {
        self.focused = false;
    }
}

impl Component for StickerPicker {
    fn register_action_handler(&mut self, tx: UnboundedSender<Action>) -> io::Result<()> {
        self.action_tx = Some(tx);
        Ok(())
    }

    fn handle_mouse_events(&mut self, mouse: MouseEvent) -> io::Result<Option<Action>> {
        match mouse.kind {
            MouseEventKind::ScrollUp => {
                self.move_selection(-(self.columns as isize));
                Ok(None)
            }
            MouseEventKind::ScrollDown => {
                self.move_selection(self.columns as isize);
                Ok(None)
            }
            MouseEventKind::Down(MouseButton::Left) => {
                let Some(popup) = self.last_popup else {
                    return Ok(None);
                };
                let inside = mouse.column >= popup.x
                    && mouse.column < popup.right()
                    && mouse.row >= popup.y
                    && mouse.row < popup.bottom();
                if !inside {
                    return Ok(Some(Action::HideStickerPicker));
                }
                if self.last_tabs.is_some_and(|tabs| {
                    mouse.row == tabs.y && mouse.column >= tabs.x && mouse.column < tabs.right()
                }) {
                    if let Some((_, _, index)) = self
                        .last_tab_ranges
                        .iter()
                        .find(|(start, end, _)| mouse.column >= *start && mouse.column < *end)
                    {
                        self.select_set(*index);
                    }
                    return Ok(None);
                }
                let Some(grid) = self.last_grid else {
                    return Ok(None);
                };
                if mouse.column < self.last_grid_left
                    || mouse.column >= grid.right()
                    || mouse.row < grid.y
                    || mouse.row >= grid.bottom()
                {
                    return Ok(None);
                }
                let col = usize::from(mouse.column - self.last_grid_left) / usize::from(CELL_WIDTH);
                let row = usize::from(mouse.row - grid.y) / usize::from(CELL_HEIGHT);
                if col >= self.columns || row >= usize::from(grid.height) / usize::from(CELL_HEIGHT)
                {
                    return Ok(None);
                }
                let index = (self.scroll_row + row) * self.columns + col;
                if index >= self.stickers().len() {
                    return Ok(None);
                }
                if self.selected == index {
                    self.pick();
                } else {
                    self.selected = index;
                }
                Ok(None)
            }
            _ => Ok(None),
        }
    }

    fn update(&mut self, action: Action) {
        match action {
            // Opens at the recent stickers; the sets are reloaded for them
            Action::ShowStickerPicker => {
                self.set_index = 0;
                self.selected = 0;
                self.scroll_row = 0;
                self.requested.clear();
                self.send(Action::LoadStickerSets);
            }
            Action::StickerSetsLoaded(sets) => self.merge_sets(sets),
            Action::StickerSetLoaded(set) => self.set_loaded(set),
            Action::StickerPickerLeft => self.move_selection(-1),
            Action::StickerPickerRight => self.move_selection(1),
            Action::StickerPickerUp => self.move_selection(-(self.columns as isize)),
            Action::StickerPickerDown => self.move_selection(self.columns as isize),
            Action::StickerPickerNextSet => self.switch_set(1),
            Action::StickerPickerPreviousSet => self.switch_set(-1),
            Action::StickerPickerSend => self.pick(),
            #[cfg(feature = "media-preview")]
            Action::PreviewDecoded(payload) => self.previews.decoded(payload),
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        let app_context = Arc::clone(&self.app_context);
        let vm = view_model::build(self);
        let layout = view::layout(area, &vm);
        self.last_popup = Some(layout.popup);
        if let Some(parts) = &layout.parts {
            self.last_tabs = Some(parts.tabs);
            self.last_grid = Some(parts.grid);
            self.last_tab_ranges.clone_from(&parts.tab_ranges);
            if vm.placeholder.is_none() {
                self.columns = parts.columns;
                self.last_grid_left = parts.grid_left;
                self.scroll_to_selection(parts.rows);
            }
        }
        let scroll_row = self.scroll_row;
        view::draw(
            frame,
            app_context.theme(),
            &vm,
            &layout,
            scroll_row,
            &mut |frame, index, inner| self.draw_image(frame, index, inner),
        );
        Ok(())
    }
}

pub mod view;
pub mod view_model;

#[cfg(test)]
mod tests;
