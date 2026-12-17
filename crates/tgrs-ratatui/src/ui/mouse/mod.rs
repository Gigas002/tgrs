//! Mouse input on the design system's lists: what a click or the wheel does.

use crossterm::event::{MouseButton, MouseEvent, MouseEventKind};
use ratatui::layout::Rect;

/// What a mouse event does to a popup list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MouseHit {
    /// Wheel up: highlight the previous row.
    Previous,
    /// Wheel down: highlight the next row.
    Next,
    /// A click on the line at this index of all the lines, counting the
    /// scrolled-out ones; it may be past the last row.
    Line(usize),
    /// A click outside the popup: close it.
    Outside,
    /// Nothing to do, e.g. a click on the border.
    None,
}

/// What `mouse` does to a list drawn at `popup` and scrolled by `offset`,
/// as returned by `tgrs_ratatui_ui::molecules::popup_list::draw`.
pub fn list_hit(mouse: MouseEvent, popup: Rect, offset: usize) -> MouseHit {
    match mouse.kind {
        MouseEventKind::ScrollUp => MouseHit::Previous,
        MouseEventKind::ScrollDown => MouseHit::Next,
        MouseEventKind::Down(MouseButton::Left) => {
            let inside = mouse.column >= popup.x
                && mouse.column < popup.right()
                && mouse.row >= popup.y
                && mouse.row < popup.bottom();
            if !inside {
                MouseHit::Outside
            } else if mouse.row > popup.y && mouse.row + 1 < popup.bottom() {
                MouseHit::Line(offset + usize::from(mouse.row - popup.y - 1))
            } else {
                MouseHit::None
            }
        }
        _ => MouseHit::None,
    }
}

#[cfg(test)]
mod tests;
