//! Conversions for TDLib storage statistics.

use tdlib_rs::types::{StorageStatistics, StorageStatisticsFast};
use tgrs_core::model::{ChatStorage, StorageUsage};

/// Builds [`StorageUsage`] from TDLib's exact and fast storage statistics.
pub fn storage_usage_from_td(
    fast: &StorageStatisticsFast,
    stats: &StorageStatistics,
    title: impl Fn(i64) -> Option<String>,
) -> StorageUsage {
    let mut chats: Vec<ChatStorage> = stats
        .by_chat
        .iter()
        .filter(|chat| chat.size > 0)
        .map(|chat| ChatStorage {
            chat_id: chat.chat_id,
            title: title(chat.chat_id).unwrap_or_default(),
            size: chat.size,
            count: chat.count,
        })
        .collect();
    chats.sort_by_key(|chat| std::cmp::Reverse(chat.size));
    StorageUsage {
        files_size: stats.size,
        file_count: stats.count,
        database_size: fast.database_size + fast.language_pack_database_size,
        log_size: fast.log_size,
        chats,
    }
}
