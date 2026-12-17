use super::*;

#[test]
fn initials_extracts_up_to_two_letters() {
    assert_eq!(initials_of("Alice Bob"), "AB");
    assert_eq!(initials_of("telegram"), "T");
    assert_eq!(initials_of("   "), "?");
}
