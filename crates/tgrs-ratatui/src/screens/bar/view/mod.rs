//! Draws a bar from the view models of its items.

use ratatui::{
    Frame,
    layout::{Constraint, Layout, Rect},
    text::{Line, Span},
    widgets::Paragraph,
};

use super::view_model::Piece;
use crate::settings::{HighlightGroup, Theme};

#[cfg(test)]
mod tests;

/// Draws `[left, right]` on the line `area`; the left ones are cut off where there is no
/// room. Returns where each of them is, the left ones first.
pub fn draw(
    frame: &mut Frame<'_>,
    area: Rect,
    theme: &Theme,
    [left, right]: &[Vec<Piece>; 2],
) -> Vec<Rect> {
    frame.render_widget(
        Paragraph::new("").style(theme.style(HighlightGroup::Normal)),
        area,
    );
    let line = |piece: &Piece| {
        let spans = piece.spans.iter();
        Line::from_iter(spans.map(|(text, group)| Span::styled(text.clone(), theme.style(*group))))
    };
    let lines = |pieces: &[Piece]| pieces.iter().map(line).collect::<Vec<_>>();
    let (left, right) = (lines(left), lines(right));
    let width = right.iter().map(|line| line.width() as u16).sum();
    let sides = Layout::horizontal([Constraint::Fill(1), Constraint::Length(width)]).areas(area);
    let [left_area, right_area]: [Rect; 2] = sides;
    let mut areas = Vec::new();
    for (lines, side) in [(left, left_area), (right, right_area)] {
        let mut x = side.x;
        for line in lines {
            let width = (line.width() as u16).min(side.right().saturating_sub(x));
            let area = Rect { x, width, ..side };
            frame.render_widget(line, area);
            areas.push(area);
            x += width;
        }
    }
    areas
}
