//! TDLib conversion and client adapter layer for `tgrs`.
//!
//! Wraps `tdlib-rs` (without replacing it), translating TDLib types and updates
//! to/from [`tgrs_core`] domain models and providing the TDLib-backed
//! [`store::Store`] and [`client::Client`].

pub mod client;
pub mod convert;
pub mod store;

/// The TDLib bindings, re-exported so callers use the same version.
pub use tdlib_rs;
