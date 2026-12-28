use std::sync::Arc;

use super::*;
use crate::ui::clock::ManualClock;

fn hints_in(focus: ComponentName) -> Vec<Hint> {
    let app_context = AppContext::for_tests_with_clock(Arc::new(ManualClock::default()));
    app_context.set_focused_component(Some(focus));
    hints(&app_context)
}

fn hint(key: &str, label: &str) -> Hint {
    Hint {
        key: key.to_owned(),
        label: label.to_owned(),
    }
}

#[test]
fn the_prompt_hints_skip_keys_that_type() {
    assert_eq!(
        hints_in(ComponentName::Prompt),
        [
            hint("Enter", "send"),
            hint("Esc", "leave"),
            hint("Alt+F1", "help"),
        ]
    );
}

#[test]
fn popups_show_their_own_keys() {
    assert_eq!(hints_in(ComponentName::Picker), Vec::new());
}

#[test]
fn the_chat_list_hints_take_the_shortest_key() {
    assert_eq!(
        hints_in(ComponentName::ChatList),
        [
            hint("Enter", "open"),
            hint("a", "chat actions"),
            hint("Space", "menu"),
            hint("Alt+F1", "help"),
            hint("q", "quit"),
        ]
    );
}
