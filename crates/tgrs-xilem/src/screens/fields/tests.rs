use super::*;

#[test]
fn the_caret_is_behind_what_was_typed() {
    assert_eq!(caret_in("555", "5555"), 4);
    assert_eq!(caret_in("555 1234", "555 91234"), 5);
    assert_eq!(caret_in("555 1234", "555 134"), 5);
    assert_eq!(caret_in("abcd", "axd"), 2);
    assert_eq!(caret_in("日本", "日x本"), 4);
    assert_eq!(caret_in("same", ""), 0);
}
