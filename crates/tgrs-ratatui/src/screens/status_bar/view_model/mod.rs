//! The status bar's hints: the keys worth knowing where the focus is.

use crate::{
    app::{action::Action, context::AppContext},
    settings::is_plain_char,
    ui::component_name::ComponentName,
};
use tgrs_i18n::t;

/// A key and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    /// The key, as the keymap names it.
    pub key: String,
    /// What it does.
    pub label: String,
}

/// The hints for the focused component whose action has a key, in order.
pub fn hints(app_context: &AppContext) -> Vec<Hint> {
    let (component, hints) = worth_knowing(app_context.focused_component());
    let hints = hints.into_iter().filter_map(|(action, label)| {
        first_key(app_context, component, action).map(|key| Hint {
            key,
            label: label.to_owned(),
        })
    });
    hints.collect()
}

/// The first key bound to `action` in `component` (or everywhere). In
/// the prompt plain characters type text, so they don't count.
fn first_key(app_context: &AppContext, component: ComponentName, action: Action) -> Option<String> {
    let keymap = app_context.keymap_config();
    let mut keys = keymap.get_key_of_single_action(component, action);
    if component == ComponentName::Prompt {
        keys.retain(|key| !is_plain_char(key));
    }
    // The shortest to read, `q` before `Ctrl+c`
    let mut keys: Vec<String> = keys.iter().map(ToString::to_string).collect();
    keys.sort_by_key(|key| (key.chars().count(), key.clone()));
    keys.into_iter().next()
}

/// The keys worth a hint where the focus is: what Enter does there first.
fn worth_knowing(focused: Option<ComponentName>) -> (ComponentName, Vec<(Action, &'static str)>) {
    let menu = (Action::ShowLeaderMenu, t!("tui-status-bar-menu"));
    let help = (Action::ShowCommandGuide, t!("tui-status-bar-help"));
    let quit = (Action::TryQuit, t!("tui-status-bar-quit"));
    match focused {
        Some(ComponentName::Prompt) => (
            ComponentName::Prompt,
            vec![
                (Action::PromptSendMessage, t!("tui-status-bar-send")),
                (Action::UnfocusComponent, t!("tui-status-bar-leave")),
                help,
            ],
        ),
        Some(ComponentName::ChatList) => (
            ComponentName::ChatList,
            vec![
                (Action::ChatListOpen, t!("tui-status-bar-open")),
                (Action::ShowChatActions, t!("tui-status-bar-chat-actions")),
                menu,
                help,
                quit,
            ],
        ),
        Some(ComponentName::ArchiveList) => (
            ComponentName::ArchiveList,
            vec![
                (Action::ArchiveListOpen, t!("tui-status-bar-open")),
                (Action::ShowChatActions, t!("tui-status-bar-chat-actions")),
                menu,
                help,
                quit,
            ],
        ),
        Some(ComponentName::TopicList) => (
            ComponentName::TopicList,
            vec![
                (Action::TopicListOpen, t!("tui-status-bar-open")),
                menu,
                help,
                quit,
            ],
        ),
        // Popups show their own keys
        Some(component) if component != ComponentName::Chat => (component, Vec::new()),
        _ => (
            ComponentName::Chat,
            vec![
                (
                    Action::ShowMessageActions,
                    t!("tui-status-bar-message-actions"),
                ),
                (
                    Action::FocusComponent(ComponentName::Prompt),
                    t!("tui-status-bar-write"),
                ),
                menu,
                help,
                quit,
            ],
        ),
    }
}

#[cfg(test)]
mod tests;
