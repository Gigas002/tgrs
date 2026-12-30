use ratatui::{Terminal, backend::TestBackend};

use super::*;

fn row(key: &str, label: &str) -> PopupRow {
    PopupRow {
        key: key.to_owned(),
        label: vec![Span::raw(label.to_owned())],
        disabled: false,
    }
}

#[test]
fn the_selection_stays_in_view() {
    assert_eq!(scroll_offset(0, 10, 4), 0);
    assert_eq!(scroll_offset(3, 10, 4), 0);
    assert_eq!(scroll_offset(4, 10, 4), 1);
    assert_eq!(scroll_offset(9, 10, 4), 6);
    assert_eq!(scroll_offset(2, 3, 4), 0, "everything fits");
    assert_eq!(scroll_offset(10, 10, 4), 0, "nothing selected");
}

#[test]
fn rows_line_up_their_keys_after_the_marker() {
    let theme = Theme::default();
    let lines = lines(&theme, &[row("r", "Reply"), row("dd", "Delete")], 0);
    let text: Vec<String> = lines.iter().map(ToString::to_string).collect();
    assert_eq!(text, ["▸  r Reply", "  dd Delete"]);
    assert_eq!(lines[0].style, theme.style(HighlightGroup::SelectedRow));
}

#[test]
fn a_disabled_row_is_dimmed() {
    let theme = Theme::default();
    let mut disabled = row("x", "Gone");
    disabled.disabled = true;
    let lines = lines(&theme, &[disabled], 1);
    let label = lines[0].spans.last().unwrap();
    assert_eq!(
        label.style,
        theme.apply(HighlightGroup::Disabled, Style::default())
    );
}

#[test]
fn the_popup_is_centered_and_titled() {
    let theme = Theme::default();
    let mut terminal = Terminal::new(TestBackend::new(30, 7)).unwrap();
    let mut drawn = None;
    terminal
        .draw(|frame| {
            drawn = Some(draw(
                frame,
                frame.area(),
                &theme,
                "Pick",
                &[row("a", "One"), row("b", "Two")],
                1,
                0,
            ));
        })
        .unwrap();
    let (popup, offset) = drawn.unwrap();
    assert_eq!((popup, offset), (Rect::new(9, 1, 11, 4), 0));
    let buffer = terminal.backend().buffer();
    let line = |y: u16| -> String { (9..20).map(|x| buffer[(x, y)].symbol()).collect() };
    assert_eq!(line(1), "┌ Pick ───┐");
    assert_eq!(line(2), "│   a One │");
    assert_eq!(line(3), "│ ▸ b Two │");
}

#[test]
fn render_draws_the_props_as_draw_does() {
    let theme = Theme::default();
    let props = Props {
        title: "Pick".to_owned(),
        rows: vec![row("a", "One"), row("b", "Two")],
        selected: 1,
        min_width: 0,
    };
    let frame_of = |by_props: bool| {
        let mut terminal = Terminal::new(TestBackend::new(30, 7)).unwrap();
        let mut drawn = None;
        terminal
            .draw(|frame| {
                drawn = Some(if by_props {
                    render(frame, frame.area(), &theme, &props)
                } else {
                    draw(frame, frame.area(), &theme, "Pick", &props.rows, 1, 0)
                });
            })
            .unwrap();
        (drawn, terminal.backend().buffer().clone())
    };
    assert_eq!(frame_of(true), frame_of(false));
}

#[test]
fn oversized_title_and_lines_do_not_overflow_u16() {
    let theme = Theme::default();
    let title = "a".repeat(65_532);
    let long_line = Line::from("b".repeat(65_534));
    let mut terminal = Terminal::new(TestBackend::new(30, 7)).unwrap();
    terminal
        .draw(|frame| {
            let rect = draw_lines(frame, frame.area(), &theme, &title, vec![long_line], 0, 0);
            assert!(rect.width <= 30);
            assert!(rect.height <= 7);
        })
        .unwrap();
}
