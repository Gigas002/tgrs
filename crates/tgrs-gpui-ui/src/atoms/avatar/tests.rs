use super::*;

#[test]
fn initials_extracts_up_to_two_letters() {
    assert_eq!(initials_of("Alice Bob"), "AB");
    assert_eq!(initials_of("telegram"), "T");
    assert_eq!(initials_of("   "), "?");
}

#[test]
fn avatar_color_is_deterministic() {
    assert_eq!(avatar_color(42), avatar_color(42));
    assert_eq!(avatar_color(-100), avatar_color(100));
}
