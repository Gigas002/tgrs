//! Pure Telegram domain logic for `tgrs`: data model, rules, formatters,
//! client contracts, in-memory store, and the open-chat message cache.
//!
//! This crate performs no IO and has no dependency on TDLib or any UI toolkit.

pub mod client;
pub mod countries;
pub mod model;
pub mod open_chat;
pub mod store;
pub mod syntax;
