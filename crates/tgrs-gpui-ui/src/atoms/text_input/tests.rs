use super::wrap_selection;

#[test]
fn wrap_selection_wraps_selected_word_and_toggles_off() {
    let (wrapped, range) = wrap_selection("hello world", 6..11, "**");
    assert_eq!(wrapped, "hello **world**");
    assert_eq!(&wrapped[range.clone()], "world");

    let (unwrapped, range2) = wrap_selection(&wrapped, range, "**");
    assert_eq!(unwrapped, "hello world");
    assert_eq!(&unwrapped[range2], "world");
}

#[test]
fn wrap_selection_inserts_empty_delimiters_at_cursor() {
    let (out, range) = wrap_selection("hello ", 6..6, "||");
    assert_eq!(out, "hello ||||");
    assert_eq!(range, 8..8);
}

#[test]
fn wrap_selection_handles_utf8_boundaries_safely() {
    let text = "привет мир";
    let (out, range) = wrap_selection(text, 0..12, "__");
    assert_eq!(out, "__привет__ мир");
    assert_eq!(&out[range], "привет");
}
