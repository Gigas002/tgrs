use super::*;

#[test]
fn a_token_is_called_by_its_path() {
    let tokens = Tokens::new(&Gui::default());
    assert_eq!(tokens.color("surface.window"), 0x17212bff);
    assert_eq!(tokens.color("message.selectionOverlay"), 0x5288c138);
    assert_eq!(tokens.size("space.md"), 12.0);
}

#[test]
fn text_and_space_follow_the_settings() {
    let tokens = Tokens::new(&Gui {
        font_size: 28.0,
        compact_mode: true,
        ..Gui::default()
    });
    assert_eq!(tokens.size("text.body"), 28.0);
    assert_eq!(tokens.size("text.micro"), 22.0);
    assert_eq!(tokens.size("space.md"), 8.0);
    assert_eq!(tokens.size("radius.pill"), 18.0);
}

#[test]
fn a_person_keeps_their_color() {
    let tokens = Tokens::new(&Gui::default());
    assert_eq!(tokens.peer(8), tokens.color("peer.1"));
    assert_eq!(tokens.peer(-3), tokens.color("peer.4"));
    tokens.peer(i64::MIN);
}

#[test]
fn a_wrong_value_names_its_token() {
    let error = Values::parse(r##"{"color": {"a": {"b": {"$value": "#12"}}}}"##).unwrap_err();
    assert!(error.contains("a.b"), "{error}");
}
