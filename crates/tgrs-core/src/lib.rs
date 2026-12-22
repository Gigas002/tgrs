//! Pure Telegram domain logic for `tgrs`: data model, rules, formatters, and
//! the open-chat message cache; and the texts every frontend shows (`i18n`).
//!
//! This crate performs no IO and has no dependency on TDLib or any UI toolkit.

pub mod i18n;
pub mod model;
pub mod open_chat;
