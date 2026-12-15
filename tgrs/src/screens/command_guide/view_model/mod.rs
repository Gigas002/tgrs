//! What the command guide shows: every key binding by section, then how media, the mouse
//! and the keymap file work.

use std::collections::HashMap;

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
        title: "Command Guide".to_owned(),
        lines: guide_lines(guide),
    })
}

/// The guide's lines: every section's key bindings, then how media, the mouse and the
/// keymap file work.
fn guide_lines(guide: &CommandGuide) -> Vec<GuideLine> {
    let keymap_config = guide.app_context.keymap_config();
    let mut lines = vec![
        GuideLine::heading("Command Guide - Keybindings"),
        GuideLine::plain(""),
        GuideLine::note("Scroll: ↑/↓ PgUp/PgDn  |  Close: Esc or Alt+F1"),
        GuideLine::plain(""),
    ];

    let empty = HashMap::new();
    // Keybindings available everywhere
    let core_window_lines = keybindings_section("Everywhere", keymap_config.core_window());
    for line in core_window_lines {
        lines.push(GuideLine::plain(line));
    }

    // Chat List
    let chat_list_lines = keybindings_section(
        "Chat List",
        keymap_config
            .section(ComponentName::ChatList)
            .unwrap_or(&empty),
    );
    for line in chat_list_lines {
        lines.push(GuideLine::plain(line));
    }

    // Archive List
    let archive_list_lines = keybindings_section(
        "Archive List",
        keymap_config
            .section(ComponentName::ArchiveList)
            .unwrap_or(&empty),
    );
    for line in archive_list_lines {
        lines.push(GuideLine::plain(line));
    }

    // Topic List
    let topic_list_lines = keybindings_section(
        "Topic List",
        keymap_config
            .section(ComponentName::TopicList)
            .unwrap_or(&empty),
    );
    for line in topic_list_lines {
        lines.push(GuideLine::plain(line));
    }

    // Chat — copy (y/Ctrl+C), edit (e), reply (r), delete (d/D)
    let chat_lines = keybindings_section(
        "Chat",
        keymap_config.section(ComponentName::Chat).unwrap_or(&empty),
    );
    for line in chat_lines {
        lines.push(GuideLine::plain(line));
    }

    // Prompt
    let prompt_lines = keybindings_section(
        "Prompt",
        keymap_config
            .section(ComponentName::Prompt)
            .unwrap_or(&empty),
    );
    for line in prompt_lines {
        lines.push(GuideLine::plain(line));
    }

    // Popups opened from the chat
    for (title, component) in [
        ("Message Actions", ComponentName::MessageActions),
        ("Send Images As", ComponentName::SendAs),
        ("Pinned Messages", ComponentName::PinnedMessagesPopup),
        ("Reaction and URL Picker", ComponentName::Picker),
        ("Sticker Picker", ComponentName::StickerPicker),
        ("Chat Actions", ComponentName::ChatActions),
        ("Profile", ComponentName::Profile),
        ("Open Chat by Username", ComponentName::FindChat),
        ("Edit Profile", ComponentName::EditProfile),
        ("Report", ComponentName::Report),
        ("Blocked List", ComponentName::BlockedList),
        ("Sessions", ComponentName::Sessions),
        ("Forward", ComponentName::Forward),
        ("Downloads", ComponentName::Downloads),
        ("Storage", ComponentName::Storage),
        ("Notification Settings", ComponentName::NotificationSettings),
        ("Privacy", ComponentName::Privacy),
        ("Leader Menu (Space)", ComponentName::LeaderMenu),
    ] {
        let section_lines =
            keybindings_section(title, keymap_config.section(component).unwrap_or(&empty));
        lines.extend(section_lines.into_iter().map(GuideLine::plain));
    }

    lines.push(GuideLine::heading("Media"));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain(
        "  Media is opened with the default application (via XDG desktop portal), e.g. mpv or an image viewer.",
    ));
    lines.push(GuideLine::plain(format!(
        "  Downloads are saved to {}.",
        guide.app_context.app_config().download_dir.display()
    )));
    lines.push(GuideLine::plain(""));

    // Mouse
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::heading("Mouse"));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain(
        "  Scroll: chat list / chat to move selection or messages.",
    ));
    lines.push(GuideLine::plain(
        "  Chat list: first click focuses list, second click opens selected chat.",
    ));
    lines.push(GuideLine::plain(
        "  Menus: click a row to select it; click the selected row again to activate.",
    ));
    lines.push(GuideLine::plain(
        "  Stickers: click a sticker to select it and click again to send; click a set tab to switch sets.",
    ));
    lines.push(GuideLine::plain(
        "  Sticker sets: Tab / Shift+Tab switches sets; scroll moves the sticker selection.",
    ));
    lines.push(GuideLine::plain(""));

    // Configuration section
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::heading("Configuration"));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain(
        "Keybindings can be customized by editing:",
    ));
    lines.push(GuideLine::code("  ~/.config/tgrs/keymap.toml"));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain("Format:"));
    lines.push(GuideLine::plain("  [component_name]"));
    lines.push(GuideLine::plain("  keymap = ["));
    lines.push(GuideLine::plain(
        "    { keys = [\"key\"], command = \"action\", description = \"...\" },",
    ));
    lines.push(GuideLine::plain("  ]"));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain(
        "Available components: core_window, chat_list, archive_list, topic_list, chat, prompt, command_guide, search_overlay, message_actions, file_upload_explorer, pinned_messages_popup, picker, sticker_picker, chat_actions, profile, find_chat, edit_profile, report, blocked_list, sessions, forward, downloads, storage, notification_settings, privacy, leader_menu, send_as",
    ));
    lines.push(GuideLine::plain(""));
    lines.push(GuideLine::plain("Example:"));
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
                    Some(&"Multiple keys...".to_string()),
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
