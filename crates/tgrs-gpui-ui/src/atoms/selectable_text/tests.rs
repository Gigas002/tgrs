use super::*;

#[test]
fn word_bounds_selects_surrounding_word() {
    let text = "Hello Telegram Desktop!";
    assert_eq!(&text[word_bounds_at(text, 7)], "Telegram");
    assert_eq!(&text[word_bounds_at(text, 0)], "Hello");
    assert_eq!(&text[word_bounds_at(text, 18)], "Desktop!");
}

#[test]
fn word_bounds_handles_unicode_and_empty() {
    assert_eq!(word_bounds_at("", 0), 0..0);
    let ru = "Привет мир";
    let range = word_bounds_at(ru, 2);
    assert_eq!(&ru[range], "Привет");
}
