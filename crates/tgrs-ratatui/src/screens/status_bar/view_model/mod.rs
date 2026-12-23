//! What the status bar shows, from its state and the focus: the message, or the hints.

use super::StatusBar;
use crate::{app::action::Action, settings::is_plain_char, ui::component_name::ComponentName};
use tgrs_i18n::t;

/// The status bar's line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StatusBarVm {
    /// A message, for a few seconds.
    Message(String),
    /// The keys worth knowing, in order.
    Hints(Vec<Hint>),
}

/// A key and what it does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    /// The key, as the keymap names it.
    pub key: String,
    /// What it does.
    pub label: String,
}

/// What `bar` shows: its message, or the hints for the focused component whose action
/// has a key.
pub fn build(bar: &StatusBar) -> StatusBarVm {
    if let Some(message) = &bar.status_message {
        return StatusBarVm::Message(message.clone());
    }
    let (component, hints) = hints(bar.app_context.focused_component());
    StatusBarVm::Hints(
        hints
            .into_iter()
            .filter_map(|(action, label)| {
                first_key(bar, component, action).map(|key| Hint {
                    key,
                    label: label.to_owned(),
                })
            })
            .collect(),
    )
}

/// The first key bound to `action` in `component` (or everywhere). In
/// the prompt plain characters type text, so they don't count.
fn first_key(bar: &StatusBar, component: ComponentName, action: Action) -> Option<String> {
    let keymap = bar.app_context.keymap_config();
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
fn hints(focused: Option<ComponentName>) -> (ComponentName, Vec<(Action, &'static str)>) {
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
