//! Native Rust Telegram backend engine for `tgrs`.
//!
//! Provides keychain-encrypted session/auth-key storage, a dedicated local
//! message/chat/queue/file database (`rusqlite` default + optional `turso`),
//! a flood-wait-respecting request scheduler, and the engine core populating
//! [`tgrs_core::store::Store`].
//!
//! Never reads or writes TDLib's database files, and deliberately omits secret
//! chats.

/// Dedicated local message, chat, topic, auth-key, send-queue, and file database.
pub mod db;
/// Authenticated encryption for MTProto auth keys and session secrets.
pub mod keyring_crypto;
/// Flood-wait-respecting request scheduler and Telegram RPC error classifier.
pub mod scheduler;
