//! Composite Xilem views (molecules) styled after official Telegram Desktop,
//! one component per module.

pub mod action_row;
pub mod chat_row;
pub mod message_card;
pub mod modal_shell;

pub use action_row::action_row;
pub use chat_row::{ChatRowProps, chat_row};
pub use message_card::{MessageCardProps, message_card};
pub use modal_shell::modal_shell;
