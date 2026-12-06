use super::*;
use crate::ui::{component_traits::HandleFocus, tests::create_test_app_context};

#[test]
fn an_empty_pane_says_so() {
    let mut list = ArchiveListWindow::new(create_test_app_context());
    list.focus();
    let vm = build(&list);
    assert_eq!(vm.title, "Archive");
    assert!(vm.focused);
    assert_eq!(vm.empty.as_deref(), Some("No archived chats"));
    assert!(vm.rows.is_empty());
}
