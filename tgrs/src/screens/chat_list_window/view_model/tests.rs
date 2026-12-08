use super::*;
use crate::{
    app::action::Action,
    ui::{
        component_traits::Component,
        tests::{create_mock_chat, create_test_app_context},
    },
};

fn list_of(names: &[&str]) -> ChatListWindow {
    let mut list = ChatListWindow::new(create_test_app_context());
    list.visible_chats = names
        .iter()
        .zip(1..)
        .map(|(name, id)| create_mock_chat(id, name))
        .collect();
    list
}

#[test]
fn only_the_chats_in_reach_get_a_row() {
    let list = list_of(&["One", "Two", "Three"]);
    let vm = build(&list, 2);
    let names: Vec<&str> = vm.list.rows.iter().map(|row| row.name.as_str()).collect();
    assert_eq!(names, ["One", "Two"]);
    assert_eq!(vm.list.title, "Chats");
    assert_eq!(vm.list.empty, None);
}

#[test]
fn the_search_bar_shows_what_was_typed_while_searching() {
    let mut list = list_of(&["Rust"]);
    assert_eq!(build(&list, 1).search, None);
    list.update(Action::ChatListSearch);
    list.search_input = "ru".to_owned();
    assert_eq!(
        build(&list, 1).search,
        Some(SearchVm {
            title: "Search chats".to_owned(),
            text: "ru_".to_owned(),
            cursor: 2,
        })
    );
}

/// The cursor went at the search text's length in bytes, so after Cyrillic or CJK text it
/// stood past the end. It goes at the text's width in columns.
#[test]
fn the_search_cursor_follows_the_texts_width() {
    let mut list = list_of(&["Rust"]);
    list.update(Action::ChatListSearch);
    for (typed, columns) in [("Привет", 6), ("日本", 4), ("ru", 2)] {
        list.search_input = typed.to_owned();
        assert_eq!(
            build(&list, 1).search.map(|s| s.cursor),
            Some(columns),
            "{typed}"
        );
    }
}
