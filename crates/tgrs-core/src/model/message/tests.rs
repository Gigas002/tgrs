use super::*;

#[test]
fn a_preview_is_one_line_of_its_length() {
    assert_eq!(one_line("  hello\nthere\n\n you ", 32), "hello there you");
    assert_eq!(one_line("hello\nthere", 8), "hello t…");
    assert_eq!(one_line("日本語", 3), "日本語");
    assert_eq!(one_line(" \n", 3), "");
}
