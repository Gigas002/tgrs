use super::*;

#[test]
fn a_token_is_called_by_its_path() {
    let tokens = Tokens::new(14.0, false);
    assert_eq!(tokens.color("surface.window"), 0x17212bff);
    assert_eq!(tokens.color("message.selectionOverlay"), 0x5288c138);
    assert_eq!(tokens.size("space.md"), 12.0);
}

#[test]
fn text_and_space_follow_the_settings() {
    let tokens = Tokens::new(28.0, true);
    assert_eq!(tokens.size("text.body"), 28.0);
    assert_eq!(tokens.size("text.micro"), 22.0);
    assert_eq!(tokens.size("space.md"), 8.0);
    assert_eq!(tokens.size("radius.pill"), 18.0);
}

#[test]
fn a_person_keeps_their_color() {
    let tokens = Tokens::new(14.0, false);
    assert_eq!(tokens.peer(8), tokens.color("peer.1"));
    assert_eq!(tokens.peer(-3), tokens.color("peer.4"));
    tokens.peer(i64::MIN);
}

#[test]
fn a_wrong_value_names_its_token() {
    let error = Values::parse(r##"{"color": {"a": {"b": {"$value": "#12"}}}}"##).unwrap_err();
    assert!(error.contains("a.b"), "{error}");
}

#[test]
fn an_own_value_replaces_the_token() {
    let mut tokens = Tokens::new(28.0, true);
    tokens.set_color("surface.window", 0x0102_0304);
    tokens.set_color("peer.1", 0x0506_07ff);
    tokens.set_size("text.body", 15.0);
    tokens.set_size("space.md", 3.0);
    assert_eq!(tokens.color("surface.window"), 0x0102_0304);
    assert_eq!(tokens.peer(8), 0x0506_07ff);
    assert_eq!(tokens.size("text.body"), 15.0);
    assert_eq!(tokens.size("space.md"), 3.0);
    assert_eq!(tokens.size("text.micro"), 22.0);
    assert_eq!(tokens.find_color("no.such"), None);
    assert_eq!(tokens.find_size("no.such"), None);
}
