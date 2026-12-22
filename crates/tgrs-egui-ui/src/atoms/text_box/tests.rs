use super::*;

#[test]
fn a_selection_is_given_back_in_bytes() {
    let ctx = Context::default();
    let id = Id::unique("box");
    let text = "жук and beetle";
    assert_eq!(selection(&ctx, id, text), text.len()..text.len());
    select(&ctx, id, text, 2..6);
    assert_eq!(selection(&ctx, id, text), 2..6);
}

#[test]
fn a_byte_inside_a_character_is_that_character() {
    assert_eq!(char_at("жук", 3), 1);
    assert_eq!(byte_at("жук", 1), 2);
    assert_eq!(byte_at("жук", 9), 6);
}
