//! Draws the notification settings popup from its view model.

use ratatui::{Frame, layout::Rect};
use tgrs_ratatui_ui::{
    molecules::popup_list::{self, Props},
    tokens::theme::Theme,
};

/// Draws `vm` in `area`; the popup's bounds and first visible row, for the mouse.
pub fn draw(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &Props) -> (Rect, usize) {
    popup_list::render(frame, area, theme, vm)
}

#[cfg(test)]
mod tests;
