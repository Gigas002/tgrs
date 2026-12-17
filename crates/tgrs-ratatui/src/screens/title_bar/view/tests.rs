use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::{screens::title_bar::view_model::build, ui::tests::buffer_lines};

#[test]
fn the_name_follows_its_label() {
    let mut terminal = Terminal::new(TestBackend::new(50, 1)).unwrap();
    let theme = Theme::default();
    terminal
        .draw(|frame| draw(frame, frame.area(), &theme, &build("1.2.3", Some("Ferris"))))
        .unwrap();
    assert_eq!(
        buffer_lines(terminal.backend().buffer())[0],
        " tgrs - v1.2.3  Connected as Ferris"
    );
    // The title in its own color
    assert_eq!(
        Some(terminal.backend().buffer()[(1, 0)].fg),
        theme.style(HighlightGroup::HeaderTitle).fg
    );
}
