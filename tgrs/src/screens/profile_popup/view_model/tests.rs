use super::*;

fn person() -> Profile {
    Profile {
        chat_id: 5,
        kind: ChatKind::Private,
        name: "Ada Lovelace".to_owned(),
        usernames: vec!["ada".to_owned()],
        bio: "Poet of science".to_owned(),
        id: 5,
        is_loaded: true,
        ..Profile::default()
    }
}

#[test]
fn the_fields_come_with_their_labels() {
    let vm = props(&person());
    assert_eq!(
        vm.fields,
        [
            ("Username".to_owned(), "@ada".to_owned()),
            ("Bio".to_owned(), "Poet of science".to_owned()),
            ("ID".to_owned(), "5".to_owned()),
        ]
    );
    assert_eq!(vm.loading, None);
}

#[test]
fn the_title_names_the_chat_and_you() {
    assert_eq!(title(&person()), "👤 Ada Lovelace");
    let group = Profile {
        kind: ChatKind::Group,
        name: "Rust".to_owned(),
        ..person()
    };
    assert_eq!(title(&group), "👥 Rust");
    let me = Profile {
        kind: ChatKind::Saved,
        is_me: true,
        ..person()
    };
    assert_eq!(title(&me), "👤 Ada Lovelace (you)");
    assert_eq!(title(&Profile::default()), "👤 Profile");
}
