use super::*;

#[test]
fn strips_csi_osc_and_c0_c1_controls() {
    assert_eq!(
        sanitize_terminal_text("hi\x1b]0;pwned\x07\x1b[31m there\x1b[0m\u{009b}2J\x07\x08"),
        "hi there"
    );
    assert_eq!(
        sanitize_terminal_text("a\x1b]2;title\x1b\\b\u{009d}osc\u{009c}c"),
        "abc"
    );
    assert_eq!(
        sanitize_terminal_text("line1\r\nline2\tcol"),
        "line1\nline2 col"
    );
}

#[test]
fn single_line_flattens_newlines_and_keeps_unicode() {
    assert_eq!(
        sanitize_terminal_line("Alice\x1b]0;evil\x07\r\nBob 👩‍💻 日本語"),
        "Alice Bob 👩‍💻 日本語"
    );
}
