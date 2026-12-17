use ratatui::{Terminal, backend::TestBackend, layout::Rect, text::Span};
use tgrs_ratatui_ui::{molecules::popup_list::PopupRow, tokens::theme::Theme};

use super::*;
use crate::ui::tests::buffer_lines;

/// The notification settings view draws the view model it is given, and nothing else.
#[test]
fn it_draws_the_view_model() {
    let vm = Props {
        title: "Title".to_owned(),
        rows: vec![
            PopupRow {
                key: "a".to_owned(),
                label: vec![Span::raw("First")],
                disabled: false,
            },
            PopupRow {
                key: String::new(),
                label: vec![Span::raw("Second")],
                disabled: true,
            },
        ],
        selected: 0,
        min_width: 20,
    };
    let mut terminal = Terminal::new(TestBackend::new(30, 6)).unwrap();
    let mut drawn = None;
    terminal
        .draw(|frame| drawn = Some(draw(frame, frame.area(), &Theme::default(), &vm)))
        .unwrap();
    assert_eq!(drawn, Some((Rect::new(5, 1, 20, 4), 0)));
    let lines = buffer_lines(terminal.backend().buffer());
    assert_eq!(lines[1].trim(), "┌ Title ───────────┐");
    assert_eq!(lines[2].trim(), "│ ▸ a First        │");
    assert_eq!(lines[3].trim(), "│     Second       │");
    assert_eq!(lines[4].trim(), "└──────────────────┘");
}
