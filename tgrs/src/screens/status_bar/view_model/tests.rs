use std::sync::Arc;

use super::*;
use crate::{
    app::context::AppContext,
    ui::{clock::ManualClock, component_traits::Component},
};

fn bar(focus: Option<ComponentName>) -> StatusBar {
    let app_context = AppContext::for_tests_with_clock(Arc::new(ManualClock::default()));
    app_context.set_focused_component(focus);
    StatusBar::new(app_context)
}

fn hint(key: &str, label: &str) -> Hint {
    Hint {
        key: key.to_owned(),
        label: label.to_owned(),
    }
}

#[test]
fn a_message_takes_the_place_of_the_hints() {
    let mut bar = bar(Some(ComponentName::Chat));
    bar.update(Action::StatusMessage("Sent".to_owned()));
    assert_eq!(build(&bar), StatusBarVm::Message("Sent".to_owned()));
}

#[test]
fn the_prompt_hints_skip_keys_that_type() {
    assert_eq!(
        build(&bar(Some(ComponentName::Prompt))),
        StatusBarVm::Hints(vec![
            hint("Enter", "send"),
            hint("Esc", "leave"),
            hint("Alt+F1", "help"),
        ])
    );
}

#[test]
fn popups_show_their_own_keys() {
    assert_eq!(
        build(&bar(Some(ComponentName::Picker))),
        StatusBarVm::Hints(vec![])
    );
}

#[test]
fn the_chat_list_hints_take_the_shortest_key() {
    assert_eq!(
        build(&bar(Some(ComponentName::ChatList))),
        StatusBarVm::Hints(vec![
            hint("Enter", "open"),
            hint("a", "chat actions"),
            hint("Space", "menu"),
            hint("Alt+F1", "help"),
            hint("q", "quit"),
        ])
    );
}
