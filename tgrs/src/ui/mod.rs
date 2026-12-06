/// Below this width the layout drops the side panes' details.
pub const SMALL_AREA_WIDTH: u16 = 100;
/// The least height the panes get.
pub const SMALL_AREA_HEIGHT: u16 = 20;
/// The chat list's widest, in percent.
pub const MAX_CHAT_LIST_SIZE: u16 = 50;
/// The chat list's narrowest, in percent.
pub const MIN_CHAT_LIST_SIZE: u16 = 10;
/// The chat list and the topic list together take at most this much of the width, in percent.
pub const MAX_SIDE_PANES_SIZE: u16 = 70;
/// The composer's most rows.
pub const MAX_PROMPT_SIZE: u16 = 20;
/// The composer's fewest rows.
pub const MIN_PROMPT_SIZE: u16 = 3;

pub mod archive_list_window;
pub mod attachment;
pub mod blocked_list;
/// The chat actions popup.
pub mod chat_actions;
/// The chat list pane.
pub mod chat_list_window;
/// The chat pane: the open chat's messages.
pub mod chat_window;
pub mod clock;
/// The command guide: every key binding.
pub mod command_guide;
/// The names the components are known by.
pub mod component_name;
/// What every component does.
pub mod component_traits;
/// The panes and the popups over them.
pub mod core_window;
pub mod downloads;
pub mod edit_profile;
pub mod events;
/// The built-in file explorer for files to send.
pub mod file_upload_explorer;
pub mod find_chat;
pub mod forward;
/// The leader menu.
pub mod leader_menu;
pub mod message;
/// The message actions popup.
pub mod message_actions;
/// Mouse input on lists.
pub mod mouse;
pub mod notification_settings;
/// A popup to pick from a list.
pub mod picker;
/// The pinned messages popup.
pub mod pinned_messages_popup;
#[cfg(feature = "media-preview")]
pub mod preview;
pub mod privacy;
pub mod profile_popup;
/// The composer.
pub mod prompt_window;
/// The line naming the message being replied to.
pub mod reply_message;
pub mod report;
pub mod search_overlay;
pub mod send_as;
pub mod sessions;
/// The status bar.
pub mod status_bar;
pub mod sticker_picker;
pub mod storage;
/// The terminal: set up, restored, and its events.
pub mod terminal;
pub mod text_input;
/// The title bar.
pub mod title_bar;
pub mod topic_list_window;
mod tui;

pub use tui::Tui;

#[cfg(test)]
mod tests;
