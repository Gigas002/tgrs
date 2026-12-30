use std::io::Cursor;

use super::*;

#[test]
fn eof_marks_authenticator_closed_without_exiting() {
    let mut auth = StdinAuthenticator::default();
    assert!(auth.can_answer());
    assert!(!auth.was_interrupted());

    let mut input = Cursor::new(Vec::<u8>::new());
    let mut out = Vec::new();
    let line = auth.read_line_from(&mut input, &mut out);

    assert!(line.is_empty());
    assert!(!auth.can_answer());
    assert!(!auth.was_interrupted());
    assert_eq!(out, b"\n");
}

#[test]
fn non_empty_input_keeps_authenticator_open() {
    let mut auth = StdinAuthenticator::default();
    let mut input = Cursor::new(b" +15550100 \n".to_vec());
    let mut out = Vec::new();

    let line = auth.read_line_from(&mut input, &mut out);
    assert_eq!(line, "+15550100");
    assert!(auth.can_answer());
}

#[test]
fn format_error_strips_terminal_escapes() {
    let formatted = format_error("bad\x1b]0;evil\x07\x1b[31m code\x07");
    assert_eq!(formatted, "tgrs: bad code");
}
