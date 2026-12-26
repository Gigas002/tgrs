//! Sanitized update replay verification harness comparing `tgrs-engine` against
//! TDLib [`tgrs_core::store::Store`] semantics (chat order, pins, archive, unread counts, and
//! cold-restart DB reload, including multi-hour offline gap recovery).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use tgrs_core::client::{BackendKind, ClientParams};
use tgrs_core::model::{
    ChatPeerKind, ChatPosition, ChatRecord, MessageEntry, TdChatList, TdMessageSender, TextSpan,
};
use tgrs_core::store::Store;

use crate::client::Client;
use crate::db::{DbError, EngineDb, UpdateState};
use crate::scheduler::RequestScheduler;
use crate::transport::fake::FakeTransport;
use crate::updates::EngineUpdate;

#[cfg(test)]
mod tests;

/// One recorded Telegram update event suitable for JSONL replay transcripts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RecordedEvent {
    /// Sets the logged-in user id.
    SetMe {
        /// Current user id.
        user_id: i64,
    },
    /// Creates or replaces a chat.
    Chat {
        /// Chat identifier.
        chat_id: i64,
        /// Chat title (redacted by [`sanitize_transcript`]).
        title: String,
        /// True for broadcast channel.
        is_channel: bool,
        /// True for group/supergroup.
        is_group: bool,
        /// True when muted.
        is_muted: bool,
        /// True when in Archive rather than Main.
        archived: bool,
        /// Sort order in its chat list.
        order: i64,
        /// True when pinned in its chat list.
        is_pinned: bool,
    },
    /// Delivers a new message into `chat_id`.
    NewMessage {
        /// Chat identifier.
        chat_id: i64,
        /// Message identifier.
        message_id: i64,
        /// Sender user identifier.
        sender_user_id: i64,
        /// Plain text (redacted by [`sanitize_transcript`]).
        text: String,
        /// Unix timestamp.
        timestamp: i32,
        /// Optional MTProto `pts`.
        pts: Option<i32>,
        /// Number of `pts` events consumed.
        pts_count: i32,
        /// Optional explicit chat sort order.
        order: Option<i64>,
    },
    /// Marks incoming messages read up to `last_read_inbox_message_id`.
    ReadInbox {
        /// Chat identifier.
        chat_id: i64,
        /// Last read incoming message id.
        last_read_inbox_message_id: i64,
        /// Resulting unread count.
        unread_count: i32,
    },
    /// Marks or unmarks a chat as unread.
    MarkUnread {
        /// Chat identifier.
        chat_id: i64,
        /// New marked-unread state.
        is_marked_as_unread: bool,
    },
    /// Moves a chat between Main and Archive or changes its order/pin.
    MoveList {
        /// Chat identifier.
        chat_id: i64,
        /// True for Archive, false for Main.
        archived: bool,
        /// New sort order.
        order: i64,
        /// New pinned flag.
        is_pinned: bool,
    },
    /// Mutes or unmutes a chat.
    Mute {
        /// Chat identifier.
        chat_id: i64,
        /// New mute state.
        is_muted: bool,
    },
    /// Edits an existing message.
    EditMessage {
        /// Chat identifier.
        chat_id: i64,
        /// Message identifier.
        message_id: i64,
        /// Replacement text (redacted by [`sanitize_transcript`]).
        text: String,
        /// Optional `pts`.
        pts: Option<i32>,
        /// Number of `pts` events consumed.
        pts_count: i32,
    },
    /// Deletes messages in `chat_id`.
    DeleteMessages {
        /// Chat identifier.
        chat_id: i64,
        /// Deleted message ids.
        message_ids: Vec<i64>,
        /// Optional `pts`.
        pts: Option<i32>,
        /// Number of `pts` events consumed.
        pts_count: i32,
    },
    /// Simulates a multi-hour offline gap where missed updates arrive via
    /// `updates.getDifference` on reconnect.
    OfflineDisconnect {
        /// Simulated offline duration in hours.
        hours: u32,
        /// Events that happened while offline.
        missed_events: Vec<RecordedEvent>,
        /// Server `pts` watermark after `getDifference`.
        resumed_pts: i32,
        /// Optional trigger event with a jumped `pts` that exposes the gap.
        trigger_after_reconnect: Option<Box<RecordedEvent>>,
    },
}

/// Redacts all human-readable titles and message text from a transcript so real
/// recordings can be shared or committed as test fixtures with zero PII.
pub fn sanitize_transcript(events: &[RecordedEvent]) -> Vec<RecordedEvent> {
    events.iter().map(sanitize_event).collect()
}

fn sanitize_event(event: &RecordedEvent) -> RecordedEvent {
    match event {
        RecordedEvent::Chat {
            chat_id,
            title: _,
            is_channel,
            is_group,
            is_muted,
            archived,
            order,
            is_pinned,
        } => RecordedEvent::Chat {
            chat_id: *chat_id,
            title: format!("Chat #{chat_id}"),
            is_channel: *is_channel,
            is_group: *is_group,
            is_muted: *is_muted,
            archived: *archived,
            order: *order,
            is_pinned: *is_pinned,
        },
        RecordedEvent::NewMessage {
            chat_id,
            message_id,
            sender_user_id,
            text,
            timestamp,
            pts,
            pts_count,
            order,
        } => RecordedEvent::NewMessage {
            chat_id: *chat_id,
            message_id: *message_id,
            sender_user_id: *sender_user_id,
            text: format!("msg#{message_id}:len={}", text.len()),
            timestamp: *timestamp,
            pts: *pts,
            pts_count: *pts_count,
            order: *order,
        },
        RecordedEvent::EditMessage {
            chat_id,
            message_id,
            text,
            pts,
            pts_count,
        } => RecordedEvent::EditMessage {
            chat_id: *chat_id,
            message_id: *message_id,
            text: format!("edit#{message_id}:len={}", text.len()),
            pts: *pts,
            pts_count: *pts_count,
        },
        RecordedEvent::OfflineDisconnect {
            hours,
            missed_events,
            resumed_pts,
            trigger_after_reconnect,
        } => RecordedEvent::OfflineDisconnect {
            hours: *hours,
            missed_events: sanitize_transcript(missed_events),
            resumed_pts: *resumed_pts,
            trigger_after_reconnect: trigger_after_reconnect
                .as_deref()
                .map(|e| Box::new(sanitize_event(e))),
        },
        other => other.clone(),
    }
}

/// Serializes a transcript as newline-delimited JSON (JSONL).
pub fn to_jsonl(events: &[RecordedEvent]) -> Result<String, serde_json::Error> {
    let mut out = String::new();
    for event in events {
        out.push_str(&serde_json::to_string(event)?);
        out.push('\n');
    }
    Ok(out)
}

/// Parses a newline-delimited JSON (JSONL) replay transcript.
pub fn from_jsonl(jsonl: &str) -> Result<Vec<RecordedEvent>, serde_json::Error> {
    let mut events = Vec::new();
    for line in jsonl.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        events.push(serde_json::from_str(trimmed)?);
    }
    Ok(events)
}

/// Per-chat parity tuple used to compare `tgrs-engine` against TDLib.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatRowParity {
    /// Chat id.
    pub chat_id: i64,
    /// Pinned flag.
    pub is_pinned: bool,
    /// Unread message count.
    pub unread_count: i32,
    /// Explicitly marked unread.
    pub is_marked_as_unread: bool,
    /// Muted flag.
    pub is_muted: bool,
    /// Latest message id, if any.
    pub last_message_id: Option<i64>,
}

/// Comparable snapshot of chat list ordering and unread counts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParitySnapshot {
    /// Main chat list rows in display order.
    pub main_list: Vec<ChatRowParity>,
    /// Archive chat list rows in display order.
    pub archive_list: Vec<ChatRowParity>,
    /// Sum of unread messages in unmuted main-list chats.
    pub unmuted_main_unread_total: i32,
    /// Last-read inbox watermarks per chat id.
    pub last_read_inbox: BTreeMap<i64, i64>,
}

impl ParitySnapshot {
    /// Captures a comparable snapshot directly from a [`Store`].
    pub fn from_store(store: &Store) -> Self {
        let map_rows = |entries: Vec<tgrs_core::model::ChatListEntry>| -> Vec<ChatRowParity> {
            entries
                .into_iter()
                .map(|e| ChatRowParity {
                    chat_id: e.chat_id,
                    is_pinned: e.is_pinned,
                    unread_count: e.unread_count,
                    is_marked_as_unread: e.is_marked_as_unread,
                    is_muted: e.is_muted,
                    last_message_id: e.last_message.map(|m| m.id()),
                })
                .collect()
        };
        let main_list = map_rows(store.chat_list());
        let archive_list = map_rows(store.archived_chat_list());
        let unmuted_main_unread_total = main_list
            .iter()
            .filter(|c| !c.is_muted)
            .map(|c| c.unread_count)
            .sum();
        let last_read_inbox = store
            .chats()
            .iter()
            .map(|(&id, c)| (id, c.last_read_inbox_message_id))
            .collect();
        Self {
            main_list,
            archive_list,
            unmuted_main_unread_total,
            last_read_inbox,
        }
    }
}

/// Replays `events` using TDLib's [`Store`] update semantics as the ground-truth oracle.
pub fn replay_tdlib_oracle(events: &[RecordedEvent]) -> ParitySnapshot {
    let store = Store::default();
    apply_oracle_slice(&store, events);
    ParitySnapshot::from_store(&store)
}

fn apply_oracle_slice(store: &Store, events: &[RecordedEvent]) {
    for event in events {
        match event {
            RecordedEvent::SetMe { user_id } => store.set_me(*user_id),
            RecordedEvent::Chat { .. } => {
                if let Some(EngineUpdate::Chat(chat)) = to_engine_update(event) {
                    store.upsert_chat(chat);
                }
            }
            RecordedEvent::NewMessage {
                chat_id,
                message_id,
                sender_user_id,
                text,
                timestamp,
                order,
                ..
            } => {
                let msg = MessageEntry::plain(
                    *message_id,
                    TdMessageSender::User(*sender_user_id),
                    text,
                    *timestamp,
                );
                let is_incoming = *sender_user_id != store.me();
                let mut chats = store.chats();
                if let Some(chat) = chats.get_mut(chat_id) {
                    chat.last_message = Some(msg);
                    if is_incoming && *message_id > chat.last_read_inbox_message_id {
                        chat.unread_count += 1;
                    }
                    let next_order = order.unwrap_or_else(|| {
                        (i64::from(*timestamp) << 32) | (*message_id & 0xFFFF_FFFF)
                    });
                    let mut positions = chat.positions.clone();
                    if let Some(pos) = positions
                        .iter_mut()
                        .find(|p| p.list == TdChatList::Main || p.list == TdChatList::Archive)
                    {
                        if !pos.is_pinned && next_order > pos.order {
                            pos.order = next_order;
                        }
                    } else {
                        positions.push(ChatPosition {
                            list: TdChatList::Main,
                            order: next_order,
                            is_pinned: false,
                        });
                    }
                    store.set_chat_positions(chat, positions);
                }
            }
            RecordedEvent::ReadInbox {
                chat_id,
                last_read_inbox_message_id,
                unread_count,
            } => {
                if let Some(chat) = store.chats().get_mut(chat_id) {
                    chat.last_read_inbox_message_id = *last_read_inbox_message_id;
                    chat.unread_count = (*unread_count).max(0);
                    if *unread_count == 0 {
                        chat.is_marked_as_unread = false;
                    }
                }
            }
            RecordedEvent::MarkUnread {
                chat_id,
                is_marked_as_unread,
            } => {
                if let Some(chat) = store.chats().get_mut(chat_id) {
                    chat.is_marked_as_unread = *is_marked_as_unread;
                }
            }
            RecordedEvent::MoveList {
                chat_id,
                archived,
                order,
                is_pinned,
            } => {
                let mut chats = store.chats();
                if let Some(chat) = chats.get_mut(chat_id) {
                    let list = if *archived {
                        TdChatList::Archive
                    } else {
                        TdChatList::Main
                    };
                    store.set_chat_positions(
                        chat,
                        vec![ChatPosition {
                            list,
                            order: *order,
                            is_pinned: *is_pinned,
                        }],
                    );
                }
            }
            RecordedEvent::Mute { chat_id, is_muted } => {
                if let Some(chat) = store.chats().get_mut(chat_id) {
                    chat.is_muted = *is_muted;
                }
            }
            RecordedEvent::EditMessage {
                chat_id,
                message_id,
                text,
                ..
            } => {
                if let Some(chat) = store.chats().get_mut(chat_id)
                    && let Some(last) = chat.last_message.as_mut()
                    && last.id() == *message_id
                {
                    last.set_parsed_content(
                        vec![vec![TextSpan::plain(text)]],
                        tgrs_core::model::MessageContentType::Text,
                        None,
                    );
                    last.set_is_edited(true);
                }
            }
            RecordedEvent::DeleteMessages { .. } => {}
            RecordedEvent::OfflineDisconnect {
                missed_events,
                trigger_after_reconnect,
                ..
            } => {
                if let Some(trigger) = trigger_after_reconnect {
                    apply_oracle_slice(store, std::slice::from_ref(trigger.as_ref()));
                }
                apply_oracle_slice(store, missed_events);
            }
        }
    }
}

/// Result of replaying a transcript through `tgrs-engine`, including a cold
/// restart hydration snapshot from `EngineDb`.
#[derive(Debug, Clone)]
pub struct EngineReplayResult {
    /// Snapshot immediately after live + offline-gap replay.
    pub live_snapshot: ParitySnapshot,
    /// Snapshot after dropping `Store` and re-hydrating from `EngineDb`.
    pub cold_restart_snapshot: ParitySnapshot,
}

/// Replays `events` through [`Client`] on `db` (handling offline disconnects
/// via `updates.getDifference`) and verifies cold-restart DB hydration.
pub async fn replay_engine(
    events: &[RecordedEvent],
    db: EngineDb,
    database_dir: &Path,
) -> Result<EngineReplayResult, DbError> {
    let store = Arc::new(Store::default());
    let transport = Arc::new(FakeTransport::new());
    let params = ClientParams {
        backend: BackendKind::Grammers,
        api_id: 1,
        api_hash: "replay".into(),
        database_dir: database_dir.to_path_buf(),
        database_encryption_key: String::new(),
        use_file_database: false,
        use_chat_info_database: true,
        use_message_database: true,
        use_test_dc: true,
        system_language_code: "en".into(),
        device_model: "replay".into(),
        system_version: "Linux".into(),
        application_version: "0.3.0".into(),
        proxy: None,
    };

    let client = Client::with_components(
        store.clone(),
        params.clone(),
        db.clone(),
        transport.clone(),
        RequestScheduler::new(),
    );

    for event in events {
        match event {
            RecordedEvent::SetMe { user_id } => {
                store.set_me(*user_id);
                db.save_me_id(*user_id).await?;
            }
            RecordedEvent::OfflineDisconnect {
                missed_events,
                resumed_pts,
                trigger_after_reconnect,
                ..
            } => {
                let updates: Vec<EngineUpdate> =
                    missed_events.iter().filter_map(to_engine_update).collect();
                transport.state().pending_difference = (
                    UpdateState {
                        pts: *resumed_pts,
                        qts: 0,
                        date: 0,
                        seq: 0,
                    },
                    updates,
                );
                if let Some(trigger) = trigger_after_reconnect {
                    if let Some(upd) = to_engine_update(trigger) {
                        client
                            .apply_update(upd)
                            .await
                            .map_err(|e| DbError::Backend(e.message))?;
                    }
                } else {
                    client
                        .sync_difference()
                        .await
                        .map_err(|e| DbError::Backend(e.message))?;
                }
            }
            other => {
                if let Some(upd) = to_engine_update(other) {
                    client
                        .apply_update(upd)
                        .await
                        .map_err(|e| DbError::Backend(e.message))?;
                }
            }
        }
    }

    let live_snapshot = ParitySnapshot::from_store(&store);

    // Cold restart: new empty Store hydrated solely from persisted EngineDb.
    let cold_store = Arc::new(Store::default());
    let cold_client = Client::with_components(
        cold_store.clone(),
        params,
        db,
        transport,
        RequestScheduler::new(),
    );
    cold_client
        .hydrate_from_db()
        .await
        .map_err(|e| DbError::Backend(e.message))?;
    let cold_restart_snapshot = ParitySnapshot::from_store(&cold_store);

    Ok(EngineReplayResult {
        live_snapshot,
        cold_restart_snapshot,
    })
}

fn to_engine_update(event: &RecordedEvent) -> Option<EngineUpdate> {
    match event {
        RecordedEvent::SetMe { .. } | RecordedEvent::OfflineDisconnect { .. } => None,
        RecordedEvent::Chat {
            chat_id,
            title,
            is_channel,
            is_group,
            is_muted,
            archived,
            order,
            is_pinned,
        } => {
            let peer = if *is_channel {
                ChatPeerKind::Supergroup {
                    group_id: *chat_id,
                    is_channel: true,
                }
            } else if *is_group {
                ChatPeerKind::Supergroup {
                    group_id: *chat_id,
                    is_channel: false,
                }
            } else {
                ChatPeerKind::Private { user_id: *chat_id }
            };
            let list = if *archived {
                TdChatList::Archive
            } else {
                TdChatList::Main
            };
            Some(EngineUpdate::Chat(ChatRecord {
                id: *chat_id,
                title: title.clone(),
                peer,
                positions: vec![ChatPosition {
                    list,
                    order: *order,
                    is_pinned: *is_pinned,
                }],
                is_muted: *is_muted,
                ..ChatRecord::default()
            }))
        }
        RecordedEvent::NewMessage {
            chat_id,
            message_id,
            sender_user_id,
            text,
            timestamp,
            pts,
            pts_count,
            order,
        } => Some(EngineUpdate::NewMessage {
            chat_id: *chat_id,
            topic: None,
            message: MessageEntry::plain(
                *message_id,
                TdMessageSender::User(*sender_user_id),
                text,
                *timestamp,
            ),
            pts: *pts,
            pts_count: *pts_count,
            silent: false,
            chat_order: *order,
        }),
        RecordedEvent::ReadInbox {
            chat_id,
            last_read_inbox_message_id,
            unread_count,
        } => Some(EngineUpdate::ChatReadInbox {
            chat_id: *chat_id,
            last_read_inbox_message_id: *last_read_inbox_message_id,
            unread_count: *unread_count,
        }),
        RecordedEvent::MarkUnread {
            chat_id,
            is_marked_as_unread,
        } => Some(EngineUpdate::ChatMarkedAsUnread {
            chat_id: *chat_id,
            is_marked_as_unread: *is_marked_as_unread,
        }),
        RecordedEvent::MoveList {
            chat_id,
            archived,
            order,
            is_pinned,
        } => Some(EngineUpdate::ChatPositions {
            chat_id: *chat_id,
            positions: vec![ChatPosition {
                list: if *archived {
                    TdChatList::Archive
                } else {
                    TdChatList::Main
                },
                order: *order,
                is_pinned: *is_pinned,
            }],
        }),
        RecordedEvent::Mute { chat_id, is_muted } => Some(EngineUpdate::ChatMuted {
            chat_id: *chat_id,
            is_muted: *is_muted,
        }),
        RecordedEvent::EditMessage {
            chat_id,
            message_id,
            text,
            pts,
            pts_count,
        } => {
            let mut msg = MessageEntry::plain(*message_id, TdMessageSender::User(0), text, 0);
            msg.set_is_edited(true);
            Some(EngineUpdate::MessageEdited {
                chat_id: *chat_id,
                message: msg,
                pts: *pts,
                pts_count: *pts_count,
            })
        }
        RecordedEvent::DeleteMessages {
            chat_id,
            message_ids,
            pts,
            pts_count,
        } => Some(EngineUpdate::MessagesDeleted {
            chat_id: *chat_id,
            message_ids: message_ids.clone(),
            pts: *pts,
            pts_count: *pts_count,
        }),
    }
}
