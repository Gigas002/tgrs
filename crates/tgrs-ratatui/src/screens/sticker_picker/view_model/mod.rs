//! What the sticker picker shows, from its state: the sets' titles, the shown set's
//! stickers or why there are none, and the selected one.

use super::StickerPicker;

/// The sticker picker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PickerVm {
    /// The frame's title.
    pub title: String,
    /// The sets' titles, as tabs; none until the sets are loaded.
    pub tabs: Vec<String>,
    /// The shown set, among `tabs`.
    pub current_tab: usize,
    /// Why the shown set has no stickers to show.
    pub placeholder: Option<String>,
    /// The shown set's stickers, by their emoji.
    pub stickers: Vec<String>,
    /// The selected sticker, among `stickers`.
    pub selected: usize,
    /// Under the grid: the selected sticker's emoji and where it is in the set.
    pub footer: Option<(String, String)>,
}

/// What `picker` shows.
pub fn build(picker: &StickerPicker) -> PickerVm {
    let current = picker.current_set();
    let placeholder = match current {
        None if picker.sets.is_none() => Some("Loading sticker sets…"),
        None => Some("No sticker sets installed"),
        Some(set) if set.stickers.is_empty() && !set.is_loaded() => Some("Loading stickers…"),
        Some(set) if set.stickers.is_empty() => Some("This set has no stickers"),
        Some(_) => None,
    };
    let stickers: Vec<String> = picker
        .stickers()
        .iter()
        .map(|sticker| sticker.emoji.clone())
        .collect();
    PickerVm {
        title: " Stickers ".to_owned(),
        tabs: picker
            .sets
            .iter()
            .flatten()
            .map(|set| format!(" {} ", set.title))
            .collect(),
        current_tab: picker.set_index,
        placeholder: placeholder.map(str::to_owned),
        footer: picker.selected_sticker().map(|sticker| {
            (
                sticker.emoji.clone(),
                format!("  {}/{}", picker.selected + 1, stickers.len()),
            )
        }),
        stickers,
        selected: picker.selected,
    }
}

#[cfg(test)]
mod tests;
