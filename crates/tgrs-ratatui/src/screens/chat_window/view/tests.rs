use ratatui::{Terminal, backend::TestBackend};

use super::*;
use crate::{screens::chat_window::view_model::Pins, ui::tests::buffer_lines};

fn vm() -> ChatVm {
    ChatVm {
        title: Title::Chat {
            icon: Some("👤".to_owned()),
            name: "Ferris".to_owned(),
            topic: None,
            activity: None,
            status: Some("online".to_owned()),
        },
        focused: false,
        empty: None,
        pins: Some(Pins {
            label: "📌 Pinned".to_owned(),
            hint: "  keys to browse".to_owned(),
            preview: "the pin".to_owned(),
        }),
        messages: Vec::new(),
        sponsored: None,
        first_laid_out: 0,
        loading: Some("Loading…".to_owned()),
    }
}

#[test]
fn the_pinned_strip_sits_under_the_title_and_loading_at_the_bottom() {
    let area = Rect::new(0, 0, 40, 10);
    let areas = areas(area, true);
    assert_eq!(areas.pins.height, 2);
    let mut terminal = Terminal::new(TestBackend::new(40, 10)).unwrap();
    let mut drawn = None;
    terminal
        .draw(|frame| {
            drawn = draw(
                frame,
                &areas,
                &Theme::default(),
                &vm(),
                &mut ListState::default(),
            );
        })
        .unwrap();
    // Only the loading row
    assert_eq!(drawn, Some(vec![(1, None)]));
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(lines[0].contains("Ferris · online"), "{lines:?}");
    assert!(lines[2].contains("keys to browse"), "{lines:?}");
    assert!(lines[3].contains("the pin"), "{lines:?}");
    assert!(lines[8].contains("Loading…"), "{lines:?}");
}

#[test]
fn without_a_chat_only_the_placeholder_shows() {
    let empty = ChatVm {
        title: Title::Plain("Chat".to_owned()),
        empty: Some("pick one".to_owned()),
        pins: None,
        ..vm()
    };
    let area = Rect::new(0, 0, 30, 9);
    let mut terminal = Terminal::new(TestBackend::new(30, 9)).unwrap();
    let mut drawn = Some(Vec::new());
    terminal
        .draw(|frame| {
            drawn = draw(
                frame,
                &areas(area, false),
                &Theme::default(),
                &empty,
                &mut ListState::default(),
            );
        })
        .unwrap();
    assert_eq!(drawn, None);
    let lines = buffer_lines(terminal.backend().buffer());
    assert!(
        lines.iter().any(|line| line.contains("pick one")),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|line| line.contains("Loading")),
        "{lines:?}"
    );
}

#[test]
fn title_and_pins_strip_escape_sequences() {
    let malicious = ChatVm {
        title: Title::Chat {
            icon: Some("👤".to_owned()),
            name: "Alice\x1b]0;pwn\x07".to_owned(),
            topic: Some(("💬".to_owned(), "General\x1b[31m".to_owned())),
            activity: None,
            status: Some("online\x07".to_owned()),
        },
        pins: Some(Pins {
            label: "📌 Pinned".to_owned(),
            hint: String::new(),
            preview: "secret\x1b[2J-pin".to_owned(),
        }),
        ..vm()
    };
    let area = Rect::new(0, 0, 50, 10);
    let mut terminal = Terminal::new(TestBackend::new(50, 10)).unwrap();
    terminal
        .draw(|frame| {
            draw(
                frame,
                &areas(area, true),
                &Theme::default(),
                &malicious,
                &mut ListState::default(),
            );
        })
        .unwrap();
    let lines = buffer_lines(terminal.backend().buffer());
    let joined = lines.join("\n");
    assert!(!joined.contains('\x1b'), "ESC leaked: {joined:?}");
    assert!(!joined.contains('\x07'), "BEL leaked: {joined:?}");
    assert!(!joined.contains("pwn"), "OSC payload leaked: {joined:?}");
    assert!(lines[0].contains("Alice"), "{lines:?}");
    assert!(lines[3].contains("secret-pin"), "{lines:?}");
}
