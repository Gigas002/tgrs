//! The screens: the panes and popups, each its state, view model and view.

pub mod archive_list_window;
pub mod bar;
/// The chat list pane.
pub mod chat_list_window;
/// The chat pane: the open chat's messages.
pub mod chat_window;
/// The command guide: every key binding.
pub mod command_guide;
/// The panes and the popups over them.
pub mod core_window;
/// The built-in file explorer for files to send.
pub mod file_upload_explorer;
/// The leader menu.
pub mod leader_menu;
pub mod popup;
/// The composer.
pub mod prompt_window;
/// The line naming the message being replied to.
pub mod reply_message;
/// The status bar.
pub mod status_bar;
pub mod sticker_picker;
/// The title bar.
pub mod title_bar;
pub mod topic_list_window;
