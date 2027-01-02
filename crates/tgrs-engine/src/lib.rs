//! Native Rust Telegram backend engine for `tgrs`.
//!
//! Provides keychain-encrypted session/auth-key storage, a dedicated local
//! message/chat/queue/file database (`rusqlite` default + optional `turso`),
//! a flood-wait-respecting request scheduler, chunked file cache manager,
//! update state machine, transport abstraction, and `EngineClient` populating
//! [`tgrs_core::store::Store`].
//!
//! Never reads or writes TDLib's database files, and deliberately omits secret
//! chats.

/// Native Rust Telegram client (`Client`, `Requests`, `Files`, `engine_capabilities`).
pub mod client;
/// Dedicated local message, chat, topic, auth-key, send-queue, and file database.
pub mod db;
/// Local file cache, chunked download/resume, and expired file reference refresh.
pub mod files;
/// Authenticated encryption for MTProto auth keys and session secrets.
pub mod keyring_crypto;
mod order;
/// Sanitized update replay harness comparing `tgrs-engine` against TDLib store semantics.
pub mod replay;
/// Flood-wait-respecting request scheduler and Telegram RPC error classifier.
pub mod scheduler;
/// Async MTProto transport abstraction and deterministic `FakeTransport`.
pub mod transport;
/// Update state machine (`pts`/`qts`/`date`/`seq`) updating `Store` and `EngineDb`.
pub mod updates;
