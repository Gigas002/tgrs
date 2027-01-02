//! Composite Xilem views (molecules) styled after official Telegram Desktop,
//! one component per module.

pub mod action_row;
pub mod beside;
pub mod bot_buttons;
pub mod bubble;
pub mod cells;
pub mod chat_row;
pub mod corner_button;
pub mod cover;
pub mod dialog;
pub mod file;
pub mod floating;
pub mod menu;
pub mod modal_box;
pub mod modal_shell;
pub mod option_row;
pub mod pages;
pub mod photo;
pub mod popup;
pub mod profile;
pub mod selection;
pub mod steps;
pub mod strip;
pub mod title_bar;

pub use action_row::action_row;
pub use chat_row::{ChatRow, chat_row};
pub use modal_shell::modal_shell;
