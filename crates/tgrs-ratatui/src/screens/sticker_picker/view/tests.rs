use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::ui::tests::buffer_lines;

fn vm(tabs: &[&str], current_tab: usize, stickers: usize) -> PickerVm {
    PickerVm {
        title: " Stickers ".to_owned(),
        tabs: tabs.iter().map(|tab| format!(" {tab} ")).collect(),
        current_tab,
        cell: (super::super::CELL_WIDTH, super::super::CELL_HEIGHT),
        placeholder: None,
        stickers: (0..stickers).map(|_| "🐱".to_owned()).collect(),
        selected: 0,
        footer: Some(("🐱".to_owned(), "  1/9".to_owned())),
    }
}

#[test]
fn tabs_on_the_left_give_way_to_the_current_one() {
    let wide = vm(&["first long title", "second long title", "third"], 2, 1);
    let layout = layout(Rect::new(0, 0, 40, 20), &wide);
    let parts = layout.parts.unwrap();
    // The first tab is dropped, and `‹ ` takes its place
    assert_eq!(parts.tab_ranges.first().map(|range| range.2), Some(1));
    assert_eq!(parts.tab_ranges[0].0, parts.tabs.x + 2);
}

#[test]
fn the_grid_fills_its_rows_and_the_images_are_asked_for_first() {
    let picker = vm(&["Cats"], 0, 9);
    let area = Rect::new(0, 0, 80, 30);
    let layout = layout(area, &picker);
    let parts = layout.parts.clone().unwrap();
    assert_eq!(parts.columns, 6);
    let mut terminal = Terminal::new(TestBackend::new(80, 30)).unwrap();
    let mut asked = Vec::new();
    terminal
        .draw(|frame| {
            draw(
                frame,
                &Theme::default(),
                &picker,
                &layout,
                0,
                &mut |_, index, _| {
                    asked.push(index);
                    index == 0
                },
            );
        })
        .unwrap();
    assert_eq!(asked, (0..9).collect::<Vec<_>>());
    let lines = buffer_lines(terminal.backend().buffer());
    let footer = &lines[usize::from(parts.footer.y)];
    assert!(footer.contains("1/9"), "{lines:?}");
    // The first sticker drew its image: no emoji in its cell
    // A cell's middle row: its border, then half of its four inner rows
    let middle = usize::from(parts.grid.y + 3);
    assert_eq!(lines[middle].matches('🐱').count(), 5, "{lines:?}");
}
