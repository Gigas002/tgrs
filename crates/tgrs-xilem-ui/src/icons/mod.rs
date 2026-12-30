//! Icons: SVGs drawn in one color.

use std::{
    collections::HashMap,
    sync::{Arc, LazyLock, Mutex},
};

use xilem::{Color, WidgetView, masonry::kurbo::Size};

mod drawing;

pub use drawing::{Drawing, drawing};

/// Icons that were read, by the address of their SVG and their color.
type Drawings = HashMap<(usize, [u8; 4]), Arc<Drawing>>;

/// The SVGs the design system draws by itself, whose `currentColor` is replaced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Icons {
    /// Navigates back inside a panel.
    pub back: &'static str,
    /// Closes a panel.
    pub close: &'static str,
    /// Before a link.
    pub link: &'static str,
    /// On a pinned chat.
    pub pin: &'static str,
    /// Opens a message's actions.
    pub more: &'static str,
    /// A selected message, or a sent receipt.
    pub check: &'static str,
    /// A read receipt.
    pub check_double: &'static str,
    /// A custom-emoji reaction badge.
    pub star: &'static str,
    /// A message that can be selected.
    pub circle: &'static str,
}

/// `icon`, an SVG, read once per color. An SVG that can't be read draws nothing.
pub fn colored(icon: &'static str, color: Color) -> Arc<Drawing> {
    static DRAWINGS: LazyLock<Mutex<Drawings>> = LazyLock::new(Mutex::default);
    let rgba = color.to_rgba8();
    let key = (icon.as_ptr() as usize, rgba.to_u8_array());
    let mut drawings = DRAWINGS.lock().unwrap_or_else(|e| e.into_inner());
    let read = drawings.entry(key).or_insert_with(|| {
        let hex = format!("#{:02x}{:02x}{:02x}", rgba.r, rgba.g, rgba.b);
        Drawing::parse(&icon.replace("currentColor", &hex))
            .unwrap_or_default()
            .into()
    });
    Arc::clone(read)
}

/// `icon`, an SVG, in `color`.
pub fn svg_icon<State: 'static>(
    icon: &'static str,
    color: Color,
    size_px: f64,
) -> impl WidgetView<State> + use<State> {
    drawing(colored(icon, color), None, Size::new(size_px, size_px))
}

#[cfg(test)]
mod tests;
