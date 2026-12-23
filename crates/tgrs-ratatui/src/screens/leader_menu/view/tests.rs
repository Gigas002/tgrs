use ratatui::{Terminal, backend::TestBackend};
use tgrs_ratatui_ui::molecules::popup_list::PopupRow;

use super::*;
use crate::ui::tests::buffer_lines;

fn props(n: usize) -> Props {
    Props {
        title: "Space".to_owned(),
        rows: (0..n)
            .map(|i| PopupRow {
                key: i.to_string(),
                label: vec![Span::raw(format!("entry {i}"))],
                disabled: false,
            })
            .collect(),
        selected: 0,
        min_width: 28,
    }
}

fn layout(vm: &Props, width: u16, height: u16) -> (Layout, Vec<String>) {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    let mut layout = None;
    terminal
        .draw(|frame| layout = Some(draw(frame, frame.area(), &Theme::default(), vm)))
        .unwrap();
    (layout.unwrap(), buffer_lines(terminal.backend().buffer()))
}

#[test]
fn entries_that_fit_the_height_take_one_column() {
    let (layout, _) = layout(&props(4), 60, 10);
    assert_eq!(layout.columns, None);
    assert_eq!(layout.offset, 0);
}

#[test]
fn too_many_for_the_height_go_side_by_side() {
    let (layout, lines) = layout(&props(6), 60, 5);
    assert_eq!(layout.columns.map(|(half, _)| half), Some(3));
    assert!(
        lines
            .iter()
            .any(|line| line.contains("entry 0") && line.contains("entry 3")),
        "{lines:?}"
    );
}
