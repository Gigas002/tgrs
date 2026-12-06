use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::{screens::command_guide::view_model::GuideLine, ui::tests::buffer_lines};

fn vm(n: usize) -> CommandGuideVm {
    CommandGuideVm {
        title: "Guide".to_owned(),
        lines: (0..n)
            .map(|i| GuideLine {
                text: format!("line {i}"),
                look: Look::Plain,
            })
            .collect(),
    }
}

#[test]
fn the_window_takes_most_of_the_screen_and_scrolls() {
    let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
    let mut inner = 0;
    terminal
        .draw(|frame| inner = draw(frame, frame.area(), &Theme::default(), &vm(20), 3))
        .unwrap();
    // 8 rows of 10, less the borders
    assert_eq!(inner, 6);
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(lines[1].contains("Guide"), "{lines:?}");
    assert!(lines[2].contains("line 3"), "{lines:?}");
    assert_eq!(max_scroll(&vm(20), inner), 14);
}

#[test]
fn it_never_scrolls_past_its_last_line() {
    let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
    terminal
        .draw(|frame| {
            draw(frame, frame.area(), &Theme::default(), &vm(8), 50);
        })
        .unwrap();
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(lines[2].contains("line 2"), "{lines:?}");
    assert!(lines[7].contains("line 7"), "{lines:?}");
}
