//! What the command guide shows: every key binding by section, then how media, the mouse
//! and the keymap file work.

use std::collections::HashMap;
use tgrs_core::t;

use super::CommandGuide;
use crate::{app::event::Event, settings::ActionBinding, ui::component_name::ComponentName};

/// The command guide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandGuideVm {
    /// The frame's title.
    pub title: String,
    /// The lines, top to bottom.
    pub lines: Vec<GuideLine>,
}

/// A line of the guide.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuideLine {
    /// What it says.
    pub text: String,
    /// How it reads.
    pub look: Look,
}

/// How a line of the guide reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// Text.
    Plain,
    /// A section's heading.
    Heading,
    /// A note about the guide itself.
    Note,
    /// An example of the keymap file.
    Code,
}

impl GuideLine {
    fn new(text: impl Into<String>, look: Look) -> Self {
        Self {
            text: text.into(),
            look,
        }
    }

    fn plain(text: impl Into<String>) -> Self {
        Self::new(text, Look::Plain)
    }

    fn heading(text: impl Into<String>) -> Self {
        Self::new(text, Look::Heading)
    }

    fn note(text: impl Into<String>) -> Self {
        Self::new(text, Look::Note)
    }

    fn code(text: impl Into<String>) -> Self {
        Self::new(text, Look::Code)
    }
}

/// What `guide` shows: None while it's closed.
pub fn build(guide: &CommandGuide) -> Option<CommandGuideVm> {
    guide.visible.then(|| CommandGuideVm {
        title: t!("tui-guide-title").to_owned(),
        lines: guide_lines(guide),
    })
}

/// The guide's lines: every section's key bindings, then how media, the mouse and the
/// keymap file work.
fn guide_lines(guide: &CommandGuide) -> Vec<GuideLine> {
    let keymap_config = guide.app_context.keymap_config();
    let mut lines = vec![
        GuideLine::heading(t!("tui-guide-heading")),
        GuideLine::plain(""),
        GuideLine::note(t!("tui-guide-hint")),
        GuideLine::plain(""),
    ];

    let empty = HashMap::new();
    // Keybindings available everywhere
    let core_window_lines =
        keybindings_section(t!("tui-guide-everywhere"), keymap_config.core_window());
    for line in core_window_lines {
        lines.push(GuideLine::plain(line));
    }

    // Chat List
    let chat_list_lines = keybindings_section(
        t!("tui-guide-chat-list"),
        keymap_config
            .section(ComponentName::ChatList)
            .unwrap_or(&empty),
    );
    for line in chat_list_lines {
        lines.push(GuideLine::plain(line));
    }

    // Archive List
    let archive_list_lines = keybindings_section(
        t!("tui-guide-archive-list"),
        keymap_config
            .section(ComponentName::ArchiveList)
            .unwrap_or(&empty),
    );
    for line in archive_list_lines {
        lines.push(GuideLine::plain(line));
    }

    // Topic List
    let topic_list_lines = keybindings_section(
        t!("tui-guide-topic-list"),
        keymap_config
            .section(ComponentName::TopicList)
            .unwrap_or(&empty),
    );
    for line in topic_list_lines {
        lines.push(GuideLine::plain(line));
    }

    // Chat — copy (y/Ctrl+C), edit (e), reply (r), delete (d/D)
    let chat_lines = keybindings_section(
        t!("tui-guide-chat"),
        keymap_config.section(ComponentName::Chat).unwrap_or(&empty),
    );
    for line in chat_lines {
        lines.push(GuideLine::plain(line));
    }

    // Prompt
    let prompt_lines = keybindings_section(
        t!("tui-guide-prompt"),
        keymap_config
            .section(ComponentName::Prompt)
            .unwrap_or(&empty),
    );
    for line in prompt_lines {
        lines.push(GuideLine::plain(line));
    }

    // Popups opened from the chat
    for (title, component) in [
        (
            t!("tui-guide-message-actions"),
            ComponentName::MessageActions,
        ),
        (t!("tui-guide-send-images-as"), ComponentName::SendAs),
        (
            t!("tui-guide-pinned-messages"),
            ComponentName::PinnedMessagesPopup,
        ),
        (
            t!("tui-guide-reaction-and-url-picker"),
            ComponentName::Picker,
        ),
        (t!("tui-guide-sticker-picker"), ComponentName::StickerPicker),
        (t!("tui-guide-chat-actions"), ComponentName::ChatActions),
        (t!("tui-guide-profile"), ComponentName::Profile),
        (
            t!("tui-guide-open-chat-by-username"),
            ComponentName::FindChat,
        ),
        (t!("tui-guide-edit-profile"), ComponentName::EditProfile),
        (t!("tui-guide-report"), ComponentName::Report),
        (t!("tui-guide-blocked-list"), ComponentName::BlockedList),
        (t!("tui-guide-sessions"), ComponentName::Sessions),
        (t!("tui-guide-forward"), ComponentName::Forward),
        (t!("tui-guide-downloads"), ComponentName::Downloads),
        (t!("tui-guide-storage"), ComponentName::Storage),
        (
            t!("tui-guide-notification-settings"),
            ComponentName::NotificationSettings,
        ),
        (t!("tui-guide-privacy"), ComponentName::Privacy),
        (t!("tui-guide-leader-menu"), ComponentName::LeaderMenu),
    ] {
        let section_lines =
            keybindings_section(title, keymap_config.section(component).unwrap_or(&empty));
        lines.extend(section_lines.into_iter().map(GuideLine::plain));
    }

    lines.push(GuideLine::heading(t!("tui-guide-media")));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain(t!("tui-guide-media-hint")));
    lines.push(GuideLine::plain(t!(
        "tui-guide-media-downloads",
        folder = guide
            .app_context
            .app_config()
            .download_dir
            .display()
            .to_string()
    )));
    lines.push(GuideLine::plain(""));

    // Mouse
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::heading(t!("tui-guide-mouse")));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain(t!("tui-guide-mouse-scroll")));
    lines.push(GuideLine::plain(t!("tui-guide-mouse-chats")));
    lines.push(GuideLine::plain(t!("tui-guide-mouse-menus")));
    lines.push(GuideLine::plain(t!("tui-guide-mouse-stickers")));
    lines.push(GuideLine::plain(t!("tui-guide-mouse-sets")));
    lines.push(GuideLine::plain(""));

    // Configuration section
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::heading(t!("tui-guide-configuration")));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain(t!("tui-guide-keymap-file")));
    lines.push(GuideLine::code("  ~/.config/tgrs/keymap.toml"));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain(t!("tui-guide-format")));
    lines.push(GuideLine::plain("  [component_name]"));
    lines.push(GuideLine::plain("  keymap = ["));
    lines.push(GuideLine::plain(
        "    { keys = [\"key\"], command = \"action\", description = \"...\" },",
    ));
    lines.push(GuideLine::plain("  ]"));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain(t!("tui-guide-components")));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain(t!("tui-guide-example")));
    lines.push(GuideLine::code("  [core_window]"));
    lines.push(GuideLine::code("  keymap = ["));
    lines.push(GuideLine::code(
        "    { keys = [\"q\"], command = \"try_quit\", description = \"Quit\" },",
    ));
    lines.push(GuideLine::code("  ]"));

    lines
}

/// Get keybindings for a component section.
fn keybindings_section(title: &str, keymap: &HashMap<Event, ActionBinding>) -> Vec<String> {
    let mut bindings = Vec::new();
    bindings.push(format!("[{}]", title));
    bindings.push(String::new());

    let mut sorted_bindings: Vec<(&Event, &ActionBinding)> = keymap.iter().collect();
    sorted_bindings.sort_by(|a, b| format!("{}", a.0).cmp(&format!("{}", b.0)));

    for (event, binding) in sorted_bindings {
        match binding {
            ActionBinding::Single { description, .. } => {
                bindings.push(format_keybinding(event, description.as_ref()));
            }
            ActionBinding::Multiple(_) => {
                // For multiple key bindings, just show the first key
                bindings.push(format_keybinding(
                    event,
                    Some(&t!("tui-guide-multiple-keys").to_string()),
                ));
            }
        }
    }

    bindings.push(String::new());
    bindings
}

/// Format a keybinding for display.
fn format_keybinding(event: &Event, description: Option<&String>) -> String {
    let key_str = format!("{}", event);
    let desc_str = description.map(|d| format!(" - {}", d)).unwrap_or_default();
    format!("{:<20}{}", key_str, desc_str)
}

#[cfg(test)]
mod tests;
