use super::*;

#[test]
fn input_routes_to_the_overlays_text_field() {
    let mut o = Overlay::FindChat {
        query: String::new(),
        lookup: Lookup::Typing,
    };
    assert!(o.set_input("@alice".into()));
    assert_eq!(o.input(), Some("@alice"));
    let mut edit = Overlay::EditProfile {
        original: ProfileEdit::default(),
        draft: ProfileEdit::default(),
        field: ProfileField::Bio,
        saving: false,
    };
    assert!(edit.set_input("hello".into()));
    assert_eq!(edit.input(), Some("hello"));
    let Overlay::EditProfile { draft, .. } = edit else {
        unreachable!()
    };
    assert_eq!(draft.bio, "hello");
    assert_eq!(draft.first_name, "");
}

#[test]
fn overlays_without_an_input_refuse_text() {
    let mut o = Overlay::Downloads;
    assert!(!o.set_input("x".into()));
    assert_eq!(o.input(), None);
    assert!(Overlay::None.is_none() && !o.is_none());
}
