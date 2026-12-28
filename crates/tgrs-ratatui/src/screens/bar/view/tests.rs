use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::ui::tests::buffer_lines;

fn piece(text: &str) -> Piece {
    Piece::text(vec![(text.to_owned(), HighlightGroup::HeaderTitle)])
}

fn drawn(width: u16, pieces: &[Vec<Piece>; 2]) -> (String, Vec<Rect>) {
    let mut terminal = Terminal::new(TestBackend::new(width, 1)).unwrap();
    let mut areas = Vec::new();
    terminal
        .draw(|frame| areas = draw(frame, frame.area(), &Theme::default(), pieces))
        .unwrap();
    // The title in its own color
    assert_eq!(
        Some(terminal.backend().buffer()[(1, 0)].fg),
        Theme::default().style(HighlightGroup::HeaderTitle).fg
    );
    (buffer_lines(terminal.backend().buffer()).remove(0), areas)
}

#[test]
fn the_items_are_at_their_side() {
    let pieces = [vec![piece(" one "), piece(" 二 ")], vec![piece(" three ")]];
    let (line, areas) = drawn(20, &pieces);
    assert_eq!(line, " one  二       three");
    let columns: Vec<_> = areas.iter().map(|area| (area.x, area.width)).collect();
    assert_eq!(columns, [(0, 5), (5, 4), (13, 7)]);
}

#[test]
fn the_left_ones_are_cut_off_first() {
    let pieces = [vec![piece(" one "), piece(" two ")], vec![piece(" three ")]];
    let (line, areas) = drawn(10, &pieces);
    assert_eq!(line, " on three");
    let widths: Vec<_> = areas.iter().map(|area| area.width).collect();
    assert_eq!(widths, [3, 0, 7]);
    let (_, areas) = drawn(4, &pieces);
    assert!(areas.iter().all(|area| area.right() <= 4), "{areas:?}");
}
