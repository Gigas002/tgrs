use super::*;

#[test]
fn avatar_color_is_deterministic() {
    assert_eq!(avatar_color(42), avatar_color(42));
    assert_eq!(avatar_color(-100), avatar_color(100));
}
