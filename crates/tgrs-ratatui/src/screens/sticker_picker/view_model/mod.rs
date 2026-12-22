//! What the sticker picker shows, from the session's: the kinds in its title, the sets'
//! titles, the grid or why it's empty, and the selected item.

use tgrs_app::session::{composer::PickerTab, view_model::composer::PickerVm as Picker};
use unicode_width::UnicodeWidthStr;

use super::{CELL_HEIGHT, CELL_WIDTH, Item, StickerPicker};

/// Columns and rows an emoji takes, its frame included.
const EMOJI_CELL: (u16, u16) = (6, 3);

/// The sticker picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerVm {
    /// The popup's title: the kinds, the shown one in brackets.
    pub title: String,
    /// The sets' titles, one tab each.
    pub tabs: Vec<String>,
    /// The shown tab.
    pub current_tab: usize,
    /// Shown in place of the grid when it is empty.
    pub placeholder: Option<String>,
    /// What each cell says: an emoji, a sticker's emoji, a GIF search.
    pub stickers: Vec<String>,
    /// Columns and rows of a cell, its frame included.
    pub cell: (u16, u16),
    /// The selected item.
    pub selected: usize,
    /// The selected item, and where it is among them.
    pub footer: Option<(String, String)>,
}

/// What `screen` shows of the session's `picker`.
pub fn build(screen: &StickerPicker, picker: &Picker) -> PickerVm {
    let stickers: Vec<String> = screen
        .items
        .iter()
        .map(|item| match item {
            Item::Emoji(emoji) => (*emoji).to_owned(),
            Item::Sticker(sticker) => sticker.emoji.clone(),
            Item::Gifs(_, label) => label.clone(),
        })
        .collect();
    let set = screen.shown.and_then(|(_, set)| set);
    let kinds: Vec<String> = picker
        .tabs
        .iter()
        .map(|tab| {
            if tab.active {
                format!("[{}]", tab.label)
            } else {
                tab.label.to_owned()
            }
        })
        .collect();
    let sets = match picker.tab {
        PickerTab::Stickers => picker.sets.as_slice(),
        PickerTab::Emoji | PickerTab::Gifs => &[],
    };
    PickerVm {
        title: format!(" {} ", kinds.join(" · ")),
        tabs: sets.iter().map(|set| format!(" {} ", set.title)).collect(),
        current_tab: sets.iter().position(|tab| Some(tab.id) == set).unwrap_or(0),
        placeholder: (stickers.is_empty()).then(|| {
            screen
                .app_context
                .session()
                .composer
                .picker
                .empty_notice()
                .to_owned()
        }),
        cell: match picker.tab {
            PickerTab::Emoji => EMOJI_CELL,
            PickerTab::Stickers => (CELL_WIDTH, CELL_HEIGHT),
            PickerTab::Gifs => {
                let widest = stickers.iter().map(|label| label.width()).max();
                (widest.unwrap_or(0) as u16 + 4, 3)
            }
        },
        footer: stickers.get(screen.selected).map(|label| {
            (
                label.clone(),
                format!("  {}/{}", screen.selected + 1, stickers.len()),
            )
        }),
        stickers,
        selected: screen.selected,
    }
}

#[cfg(test)]
mod tests;
