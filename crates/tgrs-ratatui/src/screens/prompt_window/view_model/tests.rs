use super::*;
use crate::{
    app::action::Action,
    ui::{
        component_traits::{Component, HandleFocus},
        tests::create_test_app_context,
    },
};
use ratatui::layout::Rect;

fn prompt() -> PromptWindow {
    let mut prompt = PromptWindow::new(create_test_app_context());
    prompt.read_clipboard = || Err("No clipboard in tests.".to_owned());
    prompt
}

#[test]
fn reply_title_handles_multibyte_preview_at_byte_cutoff() {
    let preview = "й".repeat(21);
    assert_eq!(reply_title(&preview), format!("Replying to: {preview}"));

    let long_preview = "й".repeat(41);
    assert_eq!(
        reply_title(&long_preview),
        format!("Replying to: {}...", "й".repeat(39))
    );
}

#[test]
fn unfocused_it_says_how_to_start_and_counts_nothing() {
    let vm = build(&prompt(), Rect::new(0, 0, 40, 3));
    assert!(matches!(&vm.body, Body::Placeholder(text) if text.starts_with("Press ")));
    assert_eq!(vm.counter, None);
    assert_eq!(vm.extra_rows, 0);
    assert_eq!(vm.title, "Message");
}

#[test]
fn the_text_wraps_and_the_count_goes_over_the_limit() {
    let mut prompt = prompt();
    prompt.focus();
    prompt.update(Action::Paste("abcdefgh".to_owned()));
    // Six columns inside the borders, one kept for the cursor: rows of five
    let vm = build(&prompt, Rect::new(0, 0, 8, 4));
    assert_eq!(
        vm.body,
        Body::Text {
            rows: vec![
                vec![("abcde".to_owned(), false)],
                vec![("fgh".to_owned(), false)],
            ],
            cursor: (3, 1),
        }
    );
    assert_eq!(vm.extra_rows, 1);
    assert_eq!(
        vm.counter,
        Some(Counter {
            text: " 8 / 4096 ".to_owned(),
            over: false,
        })
    );
    prompt.update(Action::Paste("x".repeat(4096)));
    assert!(build(&prompt, Rect::new(0, 0, 8, 4)).counter.unwrap().over);
}
