use ratatui::{buffer::Buffer, widgets::Widget};

use super::*;

fn render(block: Block<'_>, width: u16, height: u16) -> Buffer {
    let mut buffer = Buffer::empty(Rect::new(0, 0, width, height));
    block.render(buffer.area, &mut buffer);
    buffer
}

fn row(buffer: &Buffer, y: u16) -> String {
    (0..buffer.area.width)
        .map(|x| buffer[(x, y)].symbol())
        .collect()
}

#[test]
fn a_pane_is_framed_with_its_title_and_the_focused_one_stands_out() {
    let theme = Theme::default();
    let buffer = render(block(&theme, title("Chats"), false), 12, 3);
    assert_eq!(row(&buffer, 0), "┌ Chats ───┐");
    assert_eq!(row(&buffer, 2), "└──────────┘");
    let unfocused = buffer[(1, 2)].style();
    let focused = render(block(&theme, title("Chats"), true), 12, 3)[(1, 2)].style();
    assert_eq!(unfocused.fg, theme.style(HighlightGroup::PaneBorder).fg);
    assert_eq!(
        focused.fg,
        theme.style(HighlightGroup::FocusedPaneBorder).fg
    );
}

#[test]
fn the_composer_is_rounded() {
    let buffer = render(composer_block(&Theme::default(), "", false), 4, 2);
    assert_eq!(row(&buffer, 0), "╭──╮");
}

#[test]
fn an_empty_title_takes_no_room() {
    assert_eq!(title(""), "");
    assert_eq!(title("Chat"), " Chat ");
}

#[test]
fn the_selection_marker_or_as_many_spaces() {
    let theme = Theme::default();
    assert_eq!(selection_marker(&theme, true).content, "▸ ");
    assert_eq!(selection_marker(&theme, false).content, "  ");
}

#[test]
fn rows_are_found_by_position() {
    let area = Rect::new(2, 1, 10, 9);
    assert_eq!(item_at(area, 2, 1, 0, 3), Some(0));
    assert_eq!(item_at(area, 11, 7, 4, 3), Some(6));
    assert_eq!(item_at(area, 1, 1, 0, 3), None, "left of the list");
    assert_eq!(item_at(area, 2, 10, 0, 3), None, "below it");
}
