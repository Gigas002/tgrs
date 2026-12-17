//! Draws the find chat popup from its view model.

use ratatui::{Frame, layout::Rect, text::Span};

use super::view_model::{FindChatVm, Note};
use crate::{
    settings::{HighlightGroup, Theme},
    ui::text_input,
};

/// Draws `vm` centered in `area`; the popup's bounds, for the mouse.
pub fn draw(frame: &mut Frame<'_>, area: Rect, theme: &Theme, vm: &FindChatVm) -> Rect {
    let note = match &vm.note {
        Note::Hint(text) => Span::styled(text.clone(), theme.style(HighlightGroup::Hint)),
        Note::Progress(text) => Span::styled(text.clone(), theme.style(HighlightGroup::Loading)),
        Note::Error(text) => Span::styled(text.clone(), theme.style(HighlightGroup::Warning)),
    };
    text_input::draw_modal(
        frame, area, theme, &vm.title, &vm.prompt, &vm.input, note, vm.focused,
    )
}

#[cfg(test)]
mod tests;
