//! Composite Xilem views (molecules) styled after official Telegram Desktop,
//! one component per module.

pub mod action_row;
pub mod cells;
pub mod chat_row;
pub mod cover;
pub mod dialog;
pub mod message_card;
pub mod modal_shell;
pub mod steps;
pub mod strip;

pub use action_row::action_row;
pub use chat_row::{ChatRow, chat_row};
pub use message_card::{MessageCardProps, message_card};
pub use modal_shell::modal_shell;
