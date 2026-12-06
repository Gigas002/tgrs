use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::{screens::search_overlay::view_model::ResultLine, ui::tests::buffer_lines};

#[test]
fn the_results_sit_under_the_query() {
    let vm = SearchVm {
        title: " Search ".to_owned(),
        query_title: " Query ".to_owned(),
        query: "rust_".to_owned(),
        results_title: " Results ".to_owned(),
        results: vec![ResultLine {
            time: "12:00".to_owned(),
            preview: "hello".to_owned(),
        }],
    };
    let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
    terminal
        .draw(|frame| {
            draw(
                frame,
                frame.area(),
                &Theme::default(),
                &vm,
                &mut ListState::default(),
            );
        })
        .unwrap();
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(lines[0].contains("Query"), "{lines:?}");
    assert!(lines[1].contains("rust_"), "{lines:?}");
    assert!(lines[3].contains("Results"), "{lines:?}");
    assert!(lines[4].contains("[12:00] hello"), "{lines:?}");
}
