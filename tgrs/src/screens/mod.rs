//! The screens: the panes and popups, each its state, view model and view.

pub mod archive_list_window;
pub mod attachment;
pub mod blocked_list;
/// The chat actions popup.
pub mod chat_actions;
/// The chat list pane.
pub mod chat_list_window;
/// The chat pane: the open chat's messages.
pub mod chat_window;
/// The command guide: every key binding.
pub mod command_guide;
/// The panes and the popups over them.
pub mod core_window;
pub mod downloads;
pub mod edit_profile;
/// The built-in file explorer for files to send.
pub mod file_upload_explorer;
pub mod find_chat;
pub mod forward;
/// The leader menu.
pub mod leader_menu;
/// The message actions popup.
pub mod message_actions;
pub mod notification_settings;
/// A popup to pick from a list.
pub mod picker;
/// The pinned messages popup.
pub mod pinned_messages_popup;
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
/// The title bar.
pub mod title_bar;
pub mod topic_list_window;
