//! Popup to pick a sticker, an emoji or a GIF search: the sticker sets as tabs (the recent
//! stickers first) over a grid of their stickers, drawn as images with the
//! `media-preview` feature and as their emoji otherwise.
//!
//! ```text
//! ┌ Emoji · [Stickers] · GIFs ─────────────────────┐
//! │  Recent  ·  Cats  ·  Ferris                    │
//! │                                                │
//! │ ┌──────────┐                                   │
//! │ │    😀    │    😂          🐱                 │
//! │ └──────────┘                                   │
//! │                    😀  1/3                     │
//! └────────────────────────────────────────────────┘
//! ```

use std::{io, sync::Arc};

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::{Frame, layout::Rect};
use tgrs_app::session::{
    Action as SessionAction, composer::PickerTab, view_model::composer::PickerVm as Picker,
};
use tgrs_core::model::StickerEntry;
use tokio::sync::mpsc::UnboundedSender;

use crate::{
    app::action::{Action, PopupOp},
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

/// Something of the grid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Item {
    /// An emoji for the prompt.
    Emoji(&'static str),
    /// A sticker to send.
    Sticker(Box<StickerEntry>),
    /// A GIF search to start: its topic and its label.
    Gifs(&'static str, String),
}

/// Picks a sticker to send to the open chat.
pub struct StickerPicker {
    app_context: Arc<AppContext>,
    name: String,
    action_tx: Option<UnboundedSender<Action>>,
    focused: bool,
    /// What the grid shows, to start over when that changes: the tab and the sticker set.
    shown: Option<(PickerTab, Option<i64>)>,
    /// What can be picked in it.
    items: Vec<Item>,
    /// The selected item.
    selected: usize,
    /// The first grid row shown.
    scroll_row: usize,
    /// Items per grid row at the last draw.
    columns: usize,
    /// Geometry from the most recent draw, used to map clicks to tabs/cells.
    last_popup: Option<Rect>,
    last_tabs: Option<Rect>,
    last_grid: Option<Rect>,
    last_grid_left: u16,
    last_cell: (u16, u16),
    last_tab_ranges: Vec<(u16, u16, usize)>,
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
            shown: None,
            items: Vec::new(),
            selected: 0,
            scroll_row: 0,
            columns: 1,
            last_popup: None,
            last_tabs: None,
            last_grid: None,
            last_grid_left: 0,
            last_cell: (CELL_WIDTH, CELL_HEIGHT),
            last_tab_ranges: Vec::new(),
            #[cfg(feature = "media-preview")]
            previews: crate::ui::preview::ChatPreviews::with_capacity(PREVIEW_CACHE_SIZE),
        }
    }

    /// Sets the name it is known by in logs.
    pub fn with_name(mut self, name: impl AsRef<str>) -> Self {
        self.name = name.as_ref().to_string();
        self
    }

    #[cfg(feature = "media-preview")]
    fn send(&self, action: Action) {
        if let Some(tx) = self.action_tx.as_ref() {
            let _ = tx.send(action);
        }
    }

    /// The session's picker, while it's open.
    fn picker(&self) -> Option<Picker> {
        self.app_context.session().composer_vm().picker
    }

    /// Reads the session again: another tab, another set, or its stickers came.
    fn sync(&mut self) {
        let Some(picker) = self.picker() else {
            self.shown = None;
            self.items.clear();
            return;
        };
        let set = self
            .app_context
            .session()
            .composer
            .picker
            .shown_set()
            .map(|set| set.id);
        let shown = Some((
            picker.tab,
            set.filter(|_| picker.tab == PickerTab::Stickers),
        ));
        if shown != self.shown {
            self.shown = shown;
            self.selected = 0;
            self.scroll_row = 0;
        }
        self.items = match picker.tab {
            PickerTab::Emoji => picker.emojis.iter().copied().map(Item::Emoji).collect(),
            PickerTab::Stickers => picker
                .stickers
                .into_iter()
                .map(|sticker| Item::Sticker(Box::new(sticker.sticker)))
                .collect(),
            PickerTab::Gifs => picker
                .gif_topics
                .into_iter()
                .map(|(topic, label)| Item::Gifs(topic, label))
                .collect(),
        };
        self.selected = self.selected.min(self.items.len().saturating_sub(1));
    }

    /// The selected item.
    pub fn selected_item(&self) -> Option<&Item> {
        self.items.get(self.selected)
    }

    /// Shows the set `step` sets away, going around.
    fn switch_set(&self, step: isize) {
        let Some(picker) = self.picker().filter(|p| p.tab == PickerTab::Stickers) else {
            return;
        };
        let len = picker.sets.len() as isize;
        if len > 0 {
            let shown = self.shown.and_then(|(_, set)| set);
            let index = picker.sets.iter().position(|set| Some(set.id) == shown);
            let next = (index.unwrap_or(0) as isize + step).rem_euclid(len);
            self.select_set(next as usize);
        }
    }

    fn select_set(&self, index: usize) {
        let set = self
            .picker()
            .and_then(|picker| picker.sets.get(index).map(|set| set.id));
        if let Some(set) = set
            && self.shown.and_then(|(_, shown)| shown) != Some(set)
        {
            self.app_context.act(SessionAction::OpenStickerSet(set));
        }
    }

    /// Emoji, then stickers, then GIFs, going around.
    fn next_tab(&self) {
        let tab = match self.shown.map(|(tab, _)| tab) {
            Some(PickerTab::Emoji) => PickerTab::Stickers,
            Some(PickerTab::Stickers) => PickerTab::Gifs,
            _ => PickerTab::Emoji,
        };
        self.app_context.act(SessionAction::SetPickerTab(tab));
    }

    /// Moves the selection `step` items, stopping at the ends.
    fn move_selection(&mut self, step: isize) {
        let len = self.items.len();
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

    /// Sends the selected sticker, writes the emoji, or searches the GIFs.
    fn pick(&self) {
        let Some(item) = self.selected_item() else {
            return;
        };
        self.app_context.act(match item {
            Item::Emoji(emoji) => SessionAction::InsertText((*emoji).to_owned()),
            Item::Sticker(sticker) => SessionAction::SendSticker((**sticker).clone()),
            Item::Gifs(topic, _) => SessionAction::StartGifQuery((*topic).to_owned()),
        });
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
        if let Some(Item::Sticker(sticker)) = self.items.get(index).cloned()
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
                    return Ok(Some(Action::Popup(PopupOp::Close)));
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
                let col =
                    usize::from(mouse.column - self.last_grid_left) / usize::from(self.last_cell.0);
                let row = usize::from(mouse.row - grid.y) / usize::from(self.last_cell.1);
                if col >= self.columns
                    || row >= usize::from(grid.height) / usize::from(self.last_cell.1)
                {
                    return Ok(None);
                }
                let index = (self.scroll_row + row) * self.columns + col;
                if index >= self.items.len() {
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
            Action::SessionChanged => self.sync(),
            Action::StickerPickerLeft => self.move_selection(-1),
            Action::StickerPickerRight => self.move_selection(1),
            Action::StickerPickerUp => self.move_selection(-(self.columns as isize)),
            Action::StickerPickerDown => self.move_selection(self.columns as isize),
            Action::StickerPickerNextSet => self.switch_set(1),
            Action::StickerPickerPreviousSet => self.switch_set(-1),
            Action::StickerPickerNextTab => self.next_tab(),
            Action::StickerPickerSend => self.pick(),
            #[cfg(feature = "media-preview")]
            Action::PreviewDecoded(payload) => self.previews.decoded(payload),
            _ => {}
        }
    }

    fn draw(&mut self, frame: &mut Frame<'_>, area: Rect) -> io::Result<()> {
        let app_context = Arc::clone(&self.app_context);
        let Some(vm) = self.picker().map(|picker| view_model::build(self, &picker)) else {
            return Ok(());
        };
        let layout = view::layout(area, &vm);
        self.last_popup = Some(layout.popup);
        if let Some(parts) = &layout.parts {
            self.last_tabs = Some(parts.tabs);
            self.last_grid = Some(parts.grid);
            self.last_tab_ranges.clone_from(&parts.tab_ranges);
            if vm.placeholder.is_none() {
                self.last_cell = vm.cell;
                self.columns = parts.columns;
                self.last_grid_left = parts.grid_left;
                self.scroll_to_selection(parts.rows);
            }
        }
        let scroll_row = self.scroll_row;
        view::draw(
            frame,
            &app_context.look().theme,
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
