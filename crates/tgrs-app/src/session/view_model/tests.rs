use super::*;

#[test]
fn ellipsize_cuts_by_characters() {
    assert_eq!(ellipsize("héllo", 5), "héllo");
    assert_eq!(ellipsize("héllo world", 5), "héll…");
}

#[test]
fn initials_take_two_words() {
    assert_eq!(initials("ann lee smith", Initials::FirstTwo), "AL");
    assert_eq!(initials("  ", Initials::FirstTwo), "?");
    assert_eq!(initials("@bot", Initials::FirstTwo), "B");
    assert_eq!(initials("ann lee smith", Initials::FirstAndLast), "AS");
    assert_eq!(initials("ann & lee", Initials::FirstAndLast), "AL");
    assert_eq!(initials("ann", Initials::FirstAndLast), "A");
}

#[test]
fn read_marks_render() {
    assert_eq!(ReadMark::Read.prefix(), "✓✓ ");
    assert_eq!(ReadMark::Sent.suffix(), " ✓");
    assert_eq!(ReadMark::None.suffix(), "");
    assert_eq!(ReadMark::None.icon(), None);
    assert_eq!(ReadMark::Sent.icon(), Some(Icon::Check));
    assert_eq!(ReadMark::Read.icon(), Some(Icon::CheckDouble));
}

#[test]
fn decode_base64_decodes_known_bytes() {
    assert_eq!(
        decode_base64("SGVsbG8=").as_deref(),
        Some(b"Hello".as_slice())
    );
    assert!(decode_base64("not*base64").is_none());
}

#[test]
fn a_channels_color_is_that_of_its_id_in_telegram() {
    assert_eq!(color_seed(-1_001_234_567_890) % 7, -1_234_567_890 % 7);
    assert_eq!(color_seed(-42), -42);
    assert_eq!(color_seed(42), 42);
}
