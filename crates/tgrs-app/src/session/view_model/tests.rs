use super::*;

#[test]
fn ellipsize_cuts_by_characters() {
    assert_eq!(ellipsize("héllo", 5), "héllo");
    assert_eq!(ellipsize("héllo world", 5), "héll…");
}

#[test]
fn initials_take_two_words() {
    assert_eq!(initials("ann lee smith"), "AL");
    assert_eq!(initials("  "), "?");
    assert_eq!(initials("@bot"), "B");
}

#[test]
fn read_marks_render() {
    assert_eq!(ReadMark::Read.prefix(), "✓✓ ");
    assert_eq!(ReadMark::Sent.suffix(), " ✓");
    assert_eq!(ReadMark::None.suffix(), "");
}
