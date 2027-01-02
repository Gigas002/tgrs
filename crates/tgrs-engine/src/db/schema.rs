//! Dedicated SQLite-compatible schema for `tgrs-engine`.
//!
//! Stored in `<database_dir>/engine.db` — strictly separate from TDLib's
//! database files so switching backends never risks corrupting TDLib state.

/// Current schema version recorded in `meta('schema_version')`.
/// - Version 1 (up to 0.4.0): may hold self-destructing media and deleted messages.
/// - Version 2: plaintext `record_json` / `payload_json` rows.
/// - Version 3: AEAD-sealed (`ChaCha20-Poly1305`) `record_json` / `payload_json` rows when an
///   encryption key is configured.
pub const SCHEMA_VERSION: u32 = 3;
/// The key of [`SCHEMA_VERSION`] in `meta`.
pub const SCHEMA_VERSION_KEY: &str = "schema_version";

/// Filename created inside `ClientParams::database_dir` for `tgrs-engine`.
pub const ENGINE_DB_FILENAME: &str = "engine.db";

/// Individual DDL statements compatible with both SQLite 3 (`rusqlite`) and Turso.
pub const DDL_STATEMENTS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS meta (
        key TEXT PRIMARY KEY NOT NULL,
        value TEXT NOT NULL
    )",
    "CREATE TABLE IF NOT EXISTS auth_keys (
        dc_id INTEGER PRIMARY KEY NOT NULL,
        key_blob BLOB NOT NULL,
        updated_at INTEGER NOT NULL
    )",
    "CREATE TABLE IF NOT EXISTS chats (
        chat_id INTEGER PRIMARY KEY NOT NULL,
        record_json TEXT NOT NULL,
        main_order INTEGER NOT NULL,
        archive_order INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    )",
    "CREATE TABLE IF NOT EXISTS users (
        user_id INTEGER PRIMARY KEY NOT NULL,
        record_json TEXT NOT NULL,
        updated_at INTEGER NOT NULL
    )",
    "CREATE TABLE IF NOT EXISTS topics (
        chat_id INTEGER NOT NULL,
        topic_id INTEGER NOT NULL,
        record_json TEXT NOT NULL,
        PRIMARY KEY (chat_id, topic_id)
    )",
    "CREATE TABLE IF NOT EXISTS messages (
        chat_id INTEGER NOT NULL,
        topic_id INTEGER NOT NULL,
        message_id INTEGER NOT NULL,
        timestamp INTEGER NOT NULL,
        record_json TEXT NOT NULL,
        PRIMARY KEY (chat_id, message_id)
    )",
    "CREATE INDEX IF NOT EXISTS idx_messages_chat_topic_id
        ON messages (chat_id, topic_id, message_id DESC)",
    // Telegram names a deleted message of a user or a basic group without its chat
    "CREATE INDEX IF NOT EXISTS idx_messages_id ON messages (message_id)",
    // Messages of chats with an auto-delete timer
    "CREATE TABLE IF NOT EXISTS message_expiry (
        chat_id INTEGER NOT NULL,
        message_id INTEGER NOT NULL,
        expires_at INTEGER NOT NULL,
        PRIMARY KEY (chat_id, message_id)
    )",
    "CREATE TABLE IF NOT EXISTS history_gaps (
        chat_id INTEGER NOT NULL,
        topic_id INTEGER NOT NULL,
        min_id INTEGER NOT NULL,
        max_id INTEGER NOT NULL,
        PRIMARY KEY (chat_id, topic_id, min_id, max_id)
    )",
    "CREATE TABLE IF NOT EXISTS send_queue (
        local_id INTEGER PRIMARY KEY NOT NULL,
        chat_id INTEGER NOT NULL,
        topic_id INTEGER NOT NULL,
        payload_json TEXT NOT NULL,
        state TEXT NOT NULL,
        error_text TEXT NOT NULL,
        created_at INTEGER NOT NULL,
        attempts INTEGER NOT NULL
    )",
    "CREATE TABLE IF NOT EXISTS files (
        file_id INTEGER PRIMARY KEY NOT NULL,
        chat_id INTEGER NOT NULL,
        local_path TEXT NOT NULL,
        size INTEGER NOT NULL,
        downloaded_size INTEGER NOT NULL,
        completed INTEGER NOT NULL,
        last_accessed INTEGER NOT NULL
    )",
];

/// Clears everything stored about messages.
pub const CLEAR_MESSAGES: &str =
    "DELETE FROM messages; DELETE FROM message_expiry; DELETE FROM history_gaps;";

/// Stores a message: the chat, its topic if that is known, its id, when it was sent and the rest.
/// Without a topic it stays in the one it is in.
pub const UPSERT_MESSAGE: &str =
    "INSERT OR REPLACE INTO messages (chat_id, topic_id, message_id, timestamp, record_json)
     VALUES (?1, COALESCE(?2, (SELECT topic_id FROM messages WHERE chat_id = ?1 AND message_id = ?3), 0), ?3, ?4, ?5)";
