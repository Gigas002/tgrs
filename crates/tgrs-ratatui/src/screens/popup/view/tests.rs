use ratatui::{Terminal, backend::TestBackend};
use tgrs_app::qr::{Qr, Style};

use super::*;
use crate::{app::action::Action, ui::tests::buffer_lines};

fn entry(label: &str, detail: &str) -> Entry {
    Entry {
        label: label.to_owned(),
        detail: detail.to_owned(),
        action: Some(Action::Quit),
        ..Entry::default()
    }
}

fn drawn(vm: &PopupVm, selected: usize, height: u16) -> (Vec<String>, Drawn) {
    let mut terminal = Terminal::new(TestBackend::new(60, height)).unwrap();
    let mut at = None;
    terminal
        .draw(|frame| {
            let area = frame.area();
            let input = TextInput::default();
            at = Some(draw(frame, area, &Theme::default(), vm, selected, &input));
        })
        .unwrap();
    (buffer_lines(terminal.backend().buffer()), at.unwrap())
}

#[test]
fn each_line_knows_its_entry() {
    let vm = PopupVm {
        title: "Members".to_owned(),
        subtitle: "online".to_owned(),
        entries: vec![
            Entry {
                heading: "People".to_owned(),
                ..entry("Alice", "")
            },
            entry(
                "Bob",
                "a detail too long to stay beside a name in this popup",
            ),
        ],
        ..PopupVm::default()
    };
    let (lines, at) = drawn(&vm, 1, 12);
    // The subtitle, the heading, Alice, then Bob with a detail under the name
    assert_eq!(at.entries, [None, None, Some(0), Some(1), Some(1)]);
    let screen = lines.join("\n");
    assert!(screen.contains("▸ Bob"), "{screen}");
    assert!(screen.contains("People"), "{screen}");
}

#[test]
fn a_long_list_scrolls_to_the_highlight() {
    let vm = PopupVm {
        subtitle: "stays".to_owned(),
        entries: (0..30).map(|n| entry(&format!("row {n}"), "")).collect(),
        ..PopupVm::default()
    };
    let (lines, at) = drawn(&vm, 29, 10);
    let screen = lines.join("\n");
    assert!(screen.contains("▸ row 29"), "{screen}");
    assert!(screen.contains("stays"), "{screen}");
    assert_eq!(at.entries.last(), Some(&Some(29)));
}

#[test]
fn a_qr_code_is_drawn_as_it_is() {
    let code = Qr::new("https://t.me/alice", Style::default())
        .unwrap()
        .lines();
    let vm = PopupVm {
        code: code.clone(),
        ..PopupVm::default()
    };
    let mut terminal = Terminal::new(TestBackend::new(60, 30)).unwrap();
    terminal
        .draw(|frame| {
            let input = TextInput::default();
            draw(frame, frame.area(), &Theme::default(), &vm, 0, &input);
        })
        .unwrap();
    let buffer = terminal.backend().buffer();
    let screen = buffer_lines(buffer);
    // The empty rows and columns around it as well
    let top = screen
        .iter()
        .position(|line| line.contains(&code[2]))
        .unwrap()
        - 2;
    let left = screen[top + 2].find(&code[2]).unwrap();
    let left = screen[top + 2][..left].chars().count();
    for (y, line) in code.iter().enumerate() {
        for (x, block) in line.chars().enumerate() {
            let cell = &buffer[((left + x) as u16, (top + y) as u16)];
            assert_eq!(cell.symbol(), block.to_string(), "{x} {y}");
            assert_eq!((cell.fg, cell.bg), (Color::Black, Color::White), "{x} {y}");
        }
    }
}

#[test]
fn text_wraps_at_spaces_and_long_words_are_cut() {
    assert_eq!(wrap("one two three", 7), ["one two", "three"]);
    assert_eq!(wrap("abcdefgh", 3), ["abc", "def", "gh"]);
    assert_eq!(wrap("a\n\nb", 5), ["a", "", "b"]);
    assert_eq!(wrap("日本語", 4), ["日本", "語"]);
}
