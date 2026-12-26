//! TDLib conversion and client adapter layer for `tgrs`.
//!
//! Wraps `tdlib-rs` (without replacing it), translating TDLib types and updates
//! to/from [`tgrs_core`] domain models and providing the TDLib-backed
//! [`client::Client`]. No `tdlib-rs` types escape this crate.

pub mod client;
pub mod convert;
pub mod store;
