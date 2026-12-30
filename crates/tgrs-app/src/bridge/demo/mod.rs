//! Offline demo backend (`--demo`) — realistic chats, grouped
//! messages, multi-day date dividers, stickers, and `@` inline bots.

use std::{collections::HashMap, sync::Arc};

use tgrs_client::{SendAs, store::Store};
use tgrs_core::model::{
    BlockedSender, ChatPeerKind, ChatPosition, ChatRecord, ChatStorage, DeviceKind,
    InlineBotResult, InlineQueryResponse, InlineResultKind, LinkPreview, MessageEntry,
    NotificationScope, NotificationSettings, OrderedChat, PrivacySettings, Reaction, ReportOption,
    ReportStep, ScopeSettings, SessionEntry, StickerEntry, StickerSetEntry, StorageUsage,
    SupergroupRecord, TdChatList, TdMessageReplyTo, TdMessageReplyToMessage, TdMessageSender,
    TextSpan, TextStyle, TopicEntry, UserFullRecord, UserKind, UserRecord, UserStatusKind,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use super::types::{AuthPrompt, BackendCommand, BackendEvent};
use crate::clipboard;

pub(crate) const ME_ID: i64 = 1;
pub(crate) const CHAT_ALICE: i64 = 101;
pub(crate) const CHAT_RUST: i64 = 102;
pub(crate) const CHAT_DESIGN: i64 = 103;
pub(crate) const CHAT_ARCHIVE: i64 = 104;

/// Runs the in-memory demo backend until the window closes.
pub async fn run_demo_backend(
    store: Arc<Store>,
    mut cmd_rx: UnboundedReceiver<BackendCommand>,
    ev_tx: UnboundedSender<BackendEvent>,
) {
    let mut history = seed_store(&store);
    let mut next_msg_id: i64 = 1000;

    let _ = ev_tx.send(BackendEvent::AuthPrompt(AuthPrompt::Ready));
    let _ = ev_tx.send(BackendEvent::Status(
        "Demo mode: sample chats, nothing is sent".into(),
        false,
    ));
    let _ = ev_tx.send(BackendEvent::StoreUpdated {
        sidebar: true,
        timeline: true,
    });

    while let Some(cmd) = cmd_rx.recv().await {
        match cmd {
            BackendCommand::OpenChat(cid) => {
                store.set_open_chat_id_i64(cid);
                store.set_open_topic_id(None);
                store.set_open_chat_is_forum(cid == CHAT_RUST);
                if cid == CHAT_RUST {
                    store.set_open_chat_topics(demo_topics());
                } else {
                    store.set_open_chat_topics(Vec::new());
                }
                #[cfg(feature = "sponsored-messages")]
                if cid == CHAT_ARCHIVE {
                    store.set_open_chat_sponsored(demo_sponsored());
                } else {
                    store.set_open_chat_sponsored(Vec::new());
                }
                load_chat_into_store(&store, cid, &history);
                if let Some(chat) = store.chats().get_mut(&cid) {
                    chat.unread_count = 0;
                }
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::SendMessage {
                text,
                reply_to,
                reply_quote,
                edit_id,
                silent,
                ..
            } => {
                let text = text.trim().to_owned();
                if text.is_empty() {
                    continue;
                }
                let cid = store.open_chat_id_i64();
                if let Some(eid) = edit_id {
                    if let Some(list) = history.get_mut(&cid)
                        && let Some(m) = list.iter_mut().find(|m| m.id() == eid)
                    {
                        *m = MessageEntry::plain(
                            eid,
                            TdMessageSender::User(ME_ID),
                            &text,
                            m.timestamp(),
                        );
                    }
                } else {
                    next_msg_id += 1;
                    let now_secs = jiff::Timestamp::now().as_second() as i32;
                    let mut sent = MessageEntry::plain(
                        next_msg_id,
                        TdMessageSender::User(ME_ID),
                        &text,
                        now_secs,
                    );
                    sent.set_reply_to(reply_to.map(|id| {
                        TdMessageReplyTo::Message(TdMessageReplyToMessage {
                            chat_id: cid,
                            message_id: id,
                            quote: reply_quote.map(|q| q.text),
                        })
                    }));
                    history.entry(cid).or_default().push(sent);
                    let suffix = if silent { " (silently)" } else { "" };
                    let _ = ev_tx.send(BackendEvent::Status(format!("Sent{suffix}"), false));
                }
                load_chat_into_store(&store, cid, &history);
                sync_last_message(&store, cid, &history);
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::DeleteMessages {
                chat_id,
                message_ids,
                ..
            } => {
                if let Some(list) = history.get_mut(&chat_id) {
                    list.retain(|m| !message_ids.contains(&m.id()));
                }
                load_chat_into_store(&store, chat_id, &history);
                sync_last_message(&store, chat_id, &history);
                let _ = ev_tx.send(BackendEvent::Status(
                    format!("Deleted {} message(s) (demo)", message_ids.len()),
                    false,
                ));
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::LoadReactions {
                chat_id,
                message_id,
            } => {
                let _ = ev_tx.send(BackendEvent::ReactionsLoaded {
                    chat_id,
                    message_id,
                    emojis: vec![
                        "👍".to_owned(),
                        "❤️".to_owned(),
                        "🔥".to_owned(),
                        "🎉".to_owned(),
                        "😂".to_owned(),
                        "😮".to_owned(),
                    ],
                });
            }
            BackendCommand::Report(request) => {
                let step = match request.option_id.as_str() {
                    "" => ReportStep::ChooseOption {
                        title: "What is wrong with it?".to_owned(),
                        options: ["Spam", "Violence", "Other"]
                            .map(|text| ReportOption {
                                id: text.to_owned(),
                                text: text.to_owned(),
                            })
                            .to_vec(),
                    },
                    "Other" if request.text.is_empty() => ReportStep::WriteText {
                        option_id: "Other".to_owned(),
                        optional: false,
                    },
                    _ => ReportStep::Done,
                };
                if step == ReportStep::Done {
                    let _ = ev_tx.send(BackendEvent::Status("Reported (demo)".to_owned(), false));
                }
                let _ = ev_tx.send(BackendEvent::ReportStepped(step));
            }
            BackendCommand::FindUsername(name) => {
                let _ = ev_tx.send(BackendEvent::FindFailed(format!("No one is @{name}")));
            }
            BackendCommand::LoadProfile(chat_id) => {
                store
                    .users_full_info()
                    .insert(chat_id, demo_full_info("Only here to show the app"));
                let _ = ev_tx.send(BackendEvent::ProfileLoaded {
                    chat_id,
                    error: None,
                });
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: false,
                    timeline: true,
                });
            }
            BackendCommand::SaveProfile(_) => {
                let _ = ev_tx.send(BackendEvent::ProfileSaved);
            }
            #[cfg(feature = "timed-ttl")]
            BackendCommand::LoadTtlSettings => {
                let _ = ev_tx.send(BackendEvent::TtlSettingsLoaded {
                    default_auto_delete_secs: 0,
                    account_ttl_days: 180,
                });
            }
            #[cfg(feature = "timed-ttl")]
            BackendCommand::LoadReadParticipants {
                chat_id,
                message_id,
            } => {
                let _ = ev_tx.send(BackendEvent::ReadParticipantsLoaded {
                    chat_id,
                    message_id,
                    participants: vec![tgrs_core::model::ReadParticipant {
                        user_id: CHAT_ALICE,
                        read_date: 1_797_314_500,
                    }],
                });
            }
            BackendCommand::JumpToMessage(message_id) => {
                let _ = ev_tx.send(BackendEvent::JumpToMessage {
                    chat_id: store.open_chat_id_i64(),
                    message_id,
                });
            }
            BackendCommand::CopyText(text) => {
                let res = tokio::task::spawn_blocking(move || clipboard::set_text(text)).await;
                let msg = match res {
                    Ok(Ok(())) => "Copied to clipboard".to_owned(),
                    _ => "Copied to clipboard (demo)".to_owned(),
                };
                let _ = ev_tx.send(BackendEvent::Status(msg, false));
            }
            BackendCommand::SetReaction {
                chat_id,
                message_id,
                emoji,
                add,
            } => {
                let messages = history.entry(chat_id).or_default();
                if let Some(message) = messages.iter_mut().find(|m| m.id() == message_id) {
                    react(message, emoji, add);
                }
                load_chat_into_store(&store, chat_id, &history);
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: false,
                    timeline: true,
                });
            }
            BackendCommand::LoadPinnedMessages => {
                let cid = store.open_chat_id_i64();
                let pinned = history
                    .get(&cid)
                    .and_then(|v| v.first().cloned())
                    .into_iter()
                    .collect();
                let _ = ev_tx.send(BackendEvent::PinnedLoaded(pinned));
            }
            BackendCommand::SearchMessages(q) => {
                let cid = store.open_chat_id_i64();
                let ql = q.to_ascii_lowercase();
                let hits = history
                    .get(&cid)
                    .map(|v| {
                        v.iter()
                            .filter(|m| {
                                m.message_content_to_string()
                                    .to_ascii_lowercase()
                                    .contains(&ql)
                            })
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                let _ = ev_tx.send(BackendEvent::SearchResults(hits));
            }
            BackendCommand::SearchMessagesFiltered { query, filter } => {
                let cid = store.open_chat_id_i64();
                let ql = query.to_ascii_lowercase();
                let hits = history
                    .get(&cid)
                    .map(|v| {
                        v.iter()
                            .filter(|m| {
                                filter.matches(m)
                                    && (ql.is_empty()
                                        || m.message_content_to_string()
                                            .to_ascii_lowercase()
                                            .contains(&ql))
                            })
                            .cloned()
                            .collect()
                    })
                    .unwrap_or_default();
                let _ = ev_tx.send(BackendEvent::SearchResults(hits));
            }
            BackendCommand::SearchGlobalMessages(q) => {
                let ql = q.trim().to_ascii_lowercase();
                let mut hits = Vec::new();
                if !ql.is_empty() {
                    for (&cid, msgs) in &history {
                        let title = store
                            .chat_state(cid)
                            .map(|c| c.title)
                            .unwrap_or_else(|| format!("Chat #{cid}"));
                        for m in msgs {
                            if m.message_content_to_string()
                                .to_ascii_lowercase()
                                .contains(&ql)
                            {
                                hits.push(tgrs_core::model::GlobalSearchHit {
                                    chat_id: cid,
                                    chat_title: title.clone(),
                                    message: m.clone(),
                                });
                            }
                        }
                    }
                }
                let _ = ev_tx.send(BackendEvent::GlobalSearchResults(hits));
            }
            BackendCommand::JumpNextUnreadMention(cid) => {
                if let Some(m) = history.get(&cid).and_then(|v| {
                    v.iter()
                        .rev()
                        .find(|m| m.message_content_to_string().contains('@'))
                        .or_else(|| v.last())
                }) {
                    let _ = ev_tx.send(BackendEvent::JumpToMessage {
                        chat_id: cid,
                        message_id: m.id(),
                    });
                }
            }
            BackendCommand::JumpNextUnreadReaction(cid) => {
                if let Some(m) = history
                    .get(&cid)
                    .and_then(|v| v.iter().rev().find(|m| !m.reactions().is_empty()))
                {
                    let _ = ev_tx.send(BackendEvent::JumpToMessage {
                        chat_id: cid,
                        message_id: m.id(),
                    });
                } else {
                    let _ = ev_tx.send(BackendEvent::Status(
                        "No unread reactions".to_owned(),
                        false,
                    ));
                }
            }
            BackendCommand::LoadStickerSets => {
                let set = demo_sticker_set();
                let _ = ev_tx.send(BackendEvent::StickerSetsLoaded(vec![set.clone()]));
                let _ = ev_tx.send(BackendEvent::StickerSetLoaded(set));
            }
            BackendCommand::LoadStickerSet(_) => {
                let _ = ev_tx.send(BackendEvent::StickerSetLoaded(demo_sticker_set()));
            }
            BackendCommand::SendSticker { sticker, .. } => {
                let chat_id = store.open_chat_id_i64();
                next_msg_id += 1;
                let now_secs = jiff::Timestamp::now().as_second() as i32;
                history
                    .entry(chat_id)
                    .or_default()
                    .push(MessageEntry::plain(
                        next_msg_id,
                        TdMessageSender::User(ME_ID),
                        &format!("{} (sticker)", sticker.emoji),
                        now_secs,
                    ));
                load_chat_into_store(&store, chat_id, &history);
                sync_last_message(&store, chat_id, &history);
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::LoadSessions => {
                let _ = ev_tx.send(BackendEvent::SessionsLoaded(vec![
                    SessionEntry {
                        id: 1,
                        is_current: true,
                        is_unconfirmed: false,
                        is_password_pending: false,
                        application: "tgrs 0.2.1".into(),
                        device: "Linux Wayland (GPUI)".into(),
                        location: "Tokyo, JP".into(),
                        ip_address: "127.0.0.1".into(),
                        last_active: "now".into(),
                        device_kind: DeviceKind::Computer,
                    },
                    SessionEntry {
                        id: 2,
                        is_current: false,
                        is_unconfirmed: false,
                        is_password_pending: false,
                        application: "tgrs TUI 0.2.1".into(),
                        device: "Alacritty".into(),
                        location: "Tokyo, JP".into(),
                        ip_address: "127.0.0.1".into(),
                        last_active: "5m ago".into(),
                        device_kind: DeviceKind::Computer,
                    },
                ]));
            }
            BackendCommand::LoadStorage => {
                let _ = ev_tx.send(BackendEvent::StorageLoaded(StorageUsage {
                    files_size: 48 * 1024 * 1024,
                    file_count: 142,
                    database_size: 12 * 1024 * 1024,
                    log_size: 2 * 1024 * 1024,
                    chats: vec![
                        ChatStorage {
                            chat_id: CHAT_RUST,
                            title: "Linebender & GPUI".into(),
                            size: 32 * 1024 * 1024,
                            count: 98,
                        },
                        ChatStorage {
                            chat_id: CHAT_ALICE,
                            title: "Alice".into(),
                            size: 16 * 1024 * 1024,
                            count: 44,
                        },
                    ],
                }));
            }
            BackendCommand::LoadBlocked => {
                let _ = ev_tx.send(BackendEvent::BlockedLoaded(vec![BlockedSender {
                    sender: TdMessageSender::User(999),
                    name: "SpamBot".into(),
                }]));
            }
            BackendCommand::LoadPrivacy => {
                let _ = ev_tx.send(BackendEvent::PrivacyLoaded(PrivacySettings {
                    rules: Vec::new(),
                    show_read_date: true,
                }));
            }
            BackendCommand::LoadNotificationSettings(_) => {
                let _ = ev_tx.send(BackendEvent::NotificationSettingsLoaded(
                    NotificationSettings {
                        scopes: vec![
                            ScopeSettings {
                                scope: NotificationScope::PrivateChats,
                                alerts: true,
                                preview: true,
                                mentions: true,
                                pinned_messages: true,
                            },
                            ScopeSettings {
                                scope: NotificationScope::Groups,
                                alerts: true,
                                preview: true,
                                mentions: true,
                                pinned_messages: false,
                            },
                            ScopeSettings {
                                scope: NotificationScope::Channels,
                                alerts: false,
                                preview: false,
                                mentions: false,
                                pinned_messages: false,
                            },
                        ],
                        chat: None,
                    },
                ));
            }
            BackendCommand::QueryInlineBot {
                bot_username,
                query,
                ..
            } => {
                let q = if query.trim().is_empty() {
                    "trending"
                } else {
                    query.trim()
                };
                let (kind, items) = match bot_username.to_ascii_lowercase().as_str() {
                    "gif" => (
                        InlineResultKind::Gif,
                        vec![
                            (
                                format!("gif-1-{q}"),
                                format!("{q} — happy dance.gif"),
                                "480×360 · via @gif",
                            ),
                            (
                                format!("gif-2-{q}"),
                                format!("{q} — thumbs up.gif"),
                                "480×270 · via @gif",
                            ),
                            (
                                format!("gif-3-{q}"),
                                format!("{q} — mind blown.gif"),
                                "498×280 · via @gif",
                            ),
                        ],
                    ),
                    "pic" | "bing" => (
                        InlineResultKind::Photo,
                        vec![
                            (
                                format!("pic-1-{q}"),
                                format!("{q} (high-res photo)"),
                                "1280×720 · via @pic",
                            ),
                            (
                                format!("pic-2-{q}"),
                                format!("{q} (minimalist)"),
                                "1024×768 · via @pic",
                            ),
                        ],
                    ),
                    _ => (
                        InlineResultKind::Article,
                        vec![(
                            format!("art-1-{q}"),
                            format!("@{bot_username}: {q}"),
                            "Send inline result",
                        )],
                    ),
                };
                let _ = ev_tx.send(BackendEvent::InlineResultsLoaded(InlineQueryResponse {
                    query_id: 42_000,
                    bot_username,
                    query,
                    results: items
                        .into_iter()
                        .map(|(id, title, desc)| InlineBotResult {
                            id,
                            kind,
                            title,
                            description: desc.to_owned(),
                            preview: None,
                            animation: None,
                        })
                        .collect(),
                    next_offset: String::new(),
                }));
            }
            BackendCommand::SendInlineResult {
                chat_id,
                result_id,
                silent,
                ..
            } => {
                next_msg_id += 1;
                let now_secs = jiff::Timestamp::now().as_second() as i32;
                history
                    .entry(chat_id)
                    .or_default()
                    .push(MessageEntry::plain(
                        next_msg_id,
                        TdMessageSender::User(ME_ID),
                        &format!("[inline result: {result_id}]"),
                        now_secs,
                    ));
                load_chat_into_store(&store, chat_id, &history);
                sync_last_message(&store, chat_id, &history);
                let suffix = if silent { " (silently)" } else { "" };
                let _ = ev_tx.send(BackendEvent::Status(
                    format!("Sent inline result{suffix} (demo)"),
                    false,
                ));
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::LoadSponsoredMessages(cid) => {
                #[cfg(feature = "sponsored-messages")]
                if cid == CHAT_ARCHIVE {
                    store.set_open_chat_sponsored(demo_sponsored());
                    let _ = ev_tx.send(BackendEvent::StoreUpdated {
                        sidebar: false,
                        timeline: true,
                    });
                }
                #[cfg(not(feature = "sponsored-messages"))]
                let _ = cid;
            }
            BackendCommand::ViewSponsoredMessage { .. } => {}
            BackendCommand::ClickSponsoredMessage { url, .. } => {
                let _ = ev_tx.send(BackendEvent::Status(
                    if url.is_empty() {
                        "Opened sponsored message (demo)".into()
                    } else {
                        format!("Opened {url} (demo)")
                    },
                    false,
                ));
            }
            BackendCommand::LoadSharedMedia {
                chat_id,
                filter,
                from_message_id,
            } => {
                let items = history
                    .get(&chat_id)
                    .cloned()
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|m| match filter {
                        tgrs_core::model::SharedMediaFilter::Links => !m.links().is_empty(),
                        tgrs_core::model::SharedMediaFilter::Photos => m
                            .media()
                            .is_some_and(|md| md.kind == tgrs_core::model::MediaKind::Photo),
                        tgrs_core::model::SharedMediaFilter::Videos => m
                            .media()
                            .is_some_and(|md| md.kind == tgrs_core::model::MediaKind::Video),
                        tgrs_core::model::SharedMediaFilter::Files => m
                            .media()
                            .is_some_and(|md| md.kind == tgrs_core::model::MediaKind::Document),
                        tgrs_core::model::SharedMediaFilter::Music => m
                            .media()
                            .is_some_and(|md| md.kind == tgrs_core::model::MediaKind::Audio),
                        tgrs_core::model::SharedMediaFilter::Voice => m
                            .media()
                            .is_some_and(|md| md.kind == tgrs_core::model::MediaKind::Voice),
                        tgrs_core::model::SharedMediaFilter::Gifs => m
                            .media()
                            .is_some_and(|md| md.kind == tgrs_core::model::MediaKind::Animation),
                    })
                    .collect();
                let _ = ev_tx.send(BackendEvent::SharedMediaLoaded {
                    chat_id,
                    filter,
                    items,
                    append: from_message_id != 0,
                });
            }
            BackendCommand::SendFiles {
                paths,
                send_as,
                caption,
                ..
            } => {
                let cid = store.open_chat_id_i64();
                let mode = if send_as == SendAs::Photos {
                    "Photo"
                } else {
                    "File"
                };
                let summary = if caption.trim().is_empty() {
                    format!("[{mode}: {} file(s)]", paths.len())
                } else {
                    format!("[{mode}: {} file(s)] {}", paths.len(), caption.trim())
                };
                next_msg_id += 1;
                let now_secs = jiff::Timestamp::now().as_second() as i32;
                history.entry(cid).or_default().push(MessageEntry::plain(
                    next_msg_id,
                    TdMessageSender::User(ME_ID),
                    &summary,
                    now_secs,
                ));
                load_chat_into_store(&store, cid, &history);
                sync_last_message(&store, cid, &history);
                let _ = ev_tx.send(BackendEvent::Status(
                    "Sent file(s) (demo)".to_owned(),
                    false,
                ));
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            // A frontend that opens chats in the store itself asks for the history this way
            BackendCommand::LoadMoreHistory => {
                let chat_id = store.open_chat_id_i64();
                if store.open_chat_messages().is_empty() {
                    load_chat_into_store(&store, chat_id, &history);
                }
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::EnsureFileDownloaded { file_id, .. }
            | BackendCommand::EnsureAnimationReady { file_id, .. } => {
                let _ = ev_tx.send(BackendEvent::FileFailed {
                    file_id,
                    message: "the demo has no files".to_owned(),
                });
            }
            BackendCommand::ViewMessages => {
                if let Some(chat) = store.chats().get_mut(&store.open_chat_id_i64()) {
                    chat.unread_count = 0;
                }
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::LoadTopics => {
                if store.is_forum(store.open_chat_id_i64()) {
                    store.set_open_chat_topics(demo_topics());
                }
            }
            // The sample messages belong to no topic, so every topic shows them all
            BackendCommand::SelectTopic(topic) => {
                store.show_topic(topic);
                load_chat_into_store(&store, store.open_chat_id_i64(), &history);
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::LogOut => {
                let _ = ev_tx.send(BackendEvent::Status(
                    tgrs_i18n::t!("account-demo-cant-log-out").to_owned(),
                    true,
                ));
            }
            #[cfg(feature = "scheduled-messages")]
            BackendCommand::LoadScheduledMessages(chat_id) => {
                let _ = ev_tx.send(BackendEvent::ScheduledMessagesLoaded {
                    chat_id,
                    messages: Vec::new(),
                });
            }
            #[cfg(feature = "bot-keyboards")]
            BackendCommand::PressBotCallback { .. } => {
                let _ = ev_tx.send(BackendEvent::BotCallbackAnswered(
                    tgrs_core::model::CallbackAnswer {
                        message: Some("Demo bot acknowledged callback".to_owned()),
                        alert: false,
                        url: None,
                    },
                ));
            }
            #[cfg(feature = "extended-profile")]
            BackendCommand::LoadWebSessions => {
                let _ = ev_tx.send(BackendEvent::WebSessionsLoaded(vec![
                    tgrs_core::model::WebAuthorization {
                        hash: 42,
                        domain: "fragment.com".to_owned(),
                        browser: "Firefox".to_owned(),
                        platform: "Linux".to_owned(),
                        region: "Tokyo, JP".to_owned(),
                        date_active: jiff::Timestamp::now().as_second() as i32,
                    },
                ]));
            }
            #[cfg(feature = "tdesktop-theme")]
            BackendCommand::LoadCloudThemes => {
                let _ = ev_tx.send(BackendEvent::CloudThemesLoaded(vec![
                    tgrs_core::model::CloudTheme {
                        id: 1,
                        access_hash: 100,
                        slug: "night".to_owned(),
                        title: "Night Blue".to_owned(),
                        accent_color: 0x0052_88c1,
                        is_default: true,
                        is_dark: true,
                    },
                ]));
            }
            #[cfg(feature = "contacts")]
            BackendCommand::LoadContacts => {
                let _ = ev_tx.send(BackendEvent::ContactsLoaded(vec![
                    tgrs_core::model::ContactRecord {
                        user_id: CHAT_ALICE,
                        first_name: "Alice".to_owned(),
                        last_name: String::new(),
                        phone_number: "+15550101".to_owned(),
                        username: "alice".to_owned(),
                        is_online: true,
                    },
                ]));
            }
            #[cfg(feature = "contacts")]
            BackendCommand::ShareContact { chat_id, contact } => {
                next_msg_id += 1;
                let now_secs = jiff::Timestamp::now().as_second() as i32;
                let label = format!("👤 {} · {}", contact.full_name(), contact.phone_number);
                history.entry(chat_id).or_default().push(
                    MessageEntry::plain(
                        next_msg_id,
                        TdMessageSender::User(ME_ID),
                        &label,
                        now_secs,
                    )
                    .with_contact(Some(contact)),
                );
                load_chat_into_store(&store, chat_id, &history);
                sync_last_message(&store, chat_id, &history);
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::LoadNewerHistory
            | BackendCommand::LoadMoreChats(_)
            | BackendCommand::TrimCache
            | BackendCommand::Typing
            | BackendCommand::SaveDraft { .. } => {}
            other => {
                let _ = ev_tx.send(BackendEvent::Status(format!("Demo: {other:?}"), false));
            }
        }
    }
}

fn demo_sticker_set() -> StickerSetEntry {
    let emojis = ["🦀", "🚀", "🔥", "🎉", "❤️", "👍", "😂", "✨"];
    StickerSetEntry {
        id: 1,
        title: "Demo Reactions".into(),
        stickers: emojis
            .iter()
            .enumerate()
            .map(|(i, e)| StickerEntry {
                id: (i + 1) as i64,
                file_id: 10 + i as i32,
                width: 512,
                height: 512,
                emoji: (*e).to_owned(),
                preview: None,
                preview_fallback: None,
            })
            .collect(),
        size: emojis.len(),
    }
}

/// How many reacted with a thumb, and how many, the user too, with a fire.
fn demo_reactions([thumbs, fires]: [i32; 2]) -> Vec<Reaction> {
    [("👍", thumbs, false), ("🔥", fires, true)]
        .map(|(emoji, count, chosen)| Reaction {
            emoji: emoji.to_owned(),
            count,
            chosen,
        })
        .into()
}

/// Adds the user's reaction `emoji` to `message`, or takes it back.
fn react(message: &mut MessageEntry, emoji: String, add: bool) {
    let mut reactions = message.reactions().to_vec();
    match reactions.iter_mut().find(|r| r.emoji == emoji) {
        Some(reaction) if reaction.chosen != add => {
            reaction.count += if add { 1 } else { -1 };
            reaction.chosen = add;
        }
        None if add => reactions.push(Reaction {
            emoji,
            count: 1,
            chosen: true,
        }),
        _ => {}
    }
    reactions.retain(|r| r.count > 0);
    message.set_reactions(reactions);
}

/// A reply to message `id` of `chat_id`.
fn reply_in(chat_id: i64, id: i64) -> TdMessageReplyTo {
    TdMessageReplyTo::Message(TdMessageReplyToMessage {
        chat_id,
        message_id: id,
        quote: None,
    })
}

/// A message with two links, in reply to the first one of the Rust chat.
fn demo_links(id: i64, timestamp: i32) -> MessageEntry {
    let link = |url: &str| TextSpan {
        style: TextStyle {
            link: true,
            ..TextStyle::default()
        },
        ..TextSpan::plain(url)
    };
    let line = vec![
        TextSpan::plain("See "),
        link("https://www.rust-lang.org"),
        TextSpan::plain(" and "),
        link("https://docs.rs"),
    ];
    let mut message =
        MessageEntry::formatted(id, TdMessageSender::User(200), vec![line], timestamp);
    message.set_reply_to(Some(reply_in(CHAT_RUST, 10)));
    message
}

/// A message with every text style and a link preview.
fn demo_styles(id: i64, timestamp: i32) -> MessageEntry {
    let line = [
        ("bold", TextStyle::BOLD),
        ("italic", TextStyle::ITALIC),
        ("underlined", TextStyle::UNDERLINE),
        ("struck", TextStyle::STRIKETHROUGH),
        ("code", TextStyle::CODE),
        ("@mention", TextStyle::MENTION),
        ("a spoiler nobody should see at once", TextStyle::SPOILER),
        ("https://www.rust-lang.org", TextStyle::LINK),
    ]
    .into_iter()
    .flat_map(|(text, style)| [TextSpan::styled(text, style), TextSpan::plain(" ")])
    .collect();
    let mut message = MessageEntry::formatted(id, TdMessageSender::User(ME_ID), vec![], timestamp);
    let preview = LinkPreview {
        url: "https://www.rust-lang.org".into(),
        site_name: "rust-lang.org".into(),
        title: "Rust Programming Language".into(),
        description: "A language empowering everyone to build reliable and efficient software."
            .into(),
        thumbnail: None,
        show_large_media: false,
    };
    let kind = message.content_type().clone();
    message.set_parsed_content(vec![line], kind, Some(Box::new(preview)));
    message
}

fn demo_topics() -> Vec<TopicEntry> {
    vec![
        TopicEntry {
            chat_id: CHAT_RUST,
            topic_id: 1,
            name: "General".into(),
            order: 30,
            is_general: true,
            ..TopicEntry::default()
        },
        TopicEntry {
            chat_id: CHAT_RUST,
            topic_id: 2,
            name: "GPUI vs Xilem".into(),
            order: 20,
            unread_count: 3,
            ..TopicEntry::default()
        },
    ]
}

fn demo_supergroup(id: i64) -> SupergroupRecord {
    SupergroupRecord {
        id,
        active_usernames: Vec::new(),
        member_count: 3,
        is_forum: id == CHAT_RUST,
        is_channel: id == CHAT_ARCHIVE,
    }
}

fn demo_chat(id: i64, title: &str, unread_count: i32, muted: bool) -> ChatRecord {
    let peer = match id {
        CHAT_RUST | CHAT_DESIGN | CHAT_ARCHIVE => ChatPeerKind::Supergroup {
            group_id: id,
            is_channel: id == CHAT_ARCHIVE,
        },
        user_id => ChatPeerKind::Private { user_id },
    };
    ChatRecord {
        id,
        title: title.to_owned(),
        peer,
        unread_count,
        is_muted: muted,
        ..ChatRecord::default()
    }
}

fn demo_user(id: i64, first_name: &str) -> UserRecord {
    UserRecord {
        id,
        first_name: first_name.to_owned(),
        status: UserStatusKind::Empty,
        kind: UserKind::Regular,
        ..UserRecord::default()
    }
}

fn demo_full_info(bio: &str) -> UserFullRecord {
    UserFullRecord {
        bio: bio.to_owned(),
        bot_description: String::new(),
        birthdate: None,
    }
}

pub(crate) fn seed_store(store: &Store) -> HashMap<i64, Vec<MessageEntry>> {
    store.set_me(ME_ID);
    store
        .users()
        .insert(CHAT_ALICE, demo_user(CHAT_ALICE, "Alice"));
    store.users().insert(ME_ID, demo_user(ME_ID, "Ferris"));

    let add_chat = |id: i64,
                    title: &str,
                    unread: i32,
                    muted: bool,
                    pinned: bool,
                    list: TdChatList,
                    order: i64| {
        let mut c = demo_chat(id, title, unread, muted);
        let pos = ChatPosition {
            list,
            order,
            is_pinned: pinned,
        };
        c.positions.push(pos.clone());
        store.chats().insert(id, c);
        let ordered = OrderedChat {
            chat_id: id,
            position: pos,
        };
        match list {
            TdChatList::Archive => {
                store.archive_index().insert(ordered);
            }
            _ => {
                store.chats_index().insert(ordered);
            }
        }
    };

    for id in [CHAT_RUST, CHAT_DESIGN, CHAT_ARCHIVE] {
        store.supergroups().insert(id, demo_supergroup(id));
    }
    add_chat(CHAT_ALICE, "Alice", 2, false, true, TdChatList::Main, 400);
    add_chat(
        CHAT_RUST,
        "Linebender & GPUI",
        5,
        false,
        false,
        TdChatList::Main,
        300,
    );
    add_chat(
        CHAT_DESIGN,
        "UI Design Notes",
        0,
        true,
        false,
        TdChatList::Main,
        200,
    );
    add_chat(
        CHAT_ARCHIVE,
        "Old Releases",
        1,
        true,
        false,
        TdChatList::Archive,
        100,
    );

    let now = jiff::Timestamp::now().as_second() as i32;
    let mut history = HashMap::new();
    history.insert(
        CHAT_ALICE,
        vec![
            MessageEntry::plain(
                1,
                TdMessageSender::User(CHAT_ALICE),
                "Hey! Testing the new GPUI frontend for tgrs?",
                now - 90_000,
            ),
            MessageEntry::plain(
                2,
                TdMessageSender::User(ME_ID),
                "Yes! Floating right-click menus, bottom-anchored scrolling, drag multi-select, and @gif bots.",
                now - 600,
            ),
            MessageEntry::plain(
                3,
                TdMessageSender::User(ME_ID),
                "ok",
                now - 540,
            ),
            MessageEntry::plain(
                4,
                TdMessageSender::User(CHAT_ALICE),
                "Notice how short messages shrink-wrap cleanly and consecutive messages group together!",
                now - 120,
            ),
            MessageEntry::plain(
                5,
                TdMessageSender::User(CHAT_ALICE),
                "日本語 and 𝐇𝐎𝐋𝐋𝐎𝐖 𝐊𝐍𝐈𝐆𝐇𝐓 render cleanly too!",
                now - 60,
            ),
        ],
    );
    history.insert(
        CHAT_RUST,
        vec![
            MessageEntry::plain(
                10,
                TdMessageSender::User(200),
                "Welcome to GPUI 0.3 on Wayland!",
                now - 900,
            ),
            demo_links(12, now - 500),
            MessageEntry::plain(
                11,
                TdMessageSender::User(ME_ID),
                "Shared libtgrs + tgrs-app + config.toml across TUI, Xilem, and GPUI.",
                now - 400,
            ),
        ],
    );
    history.insert(
        CHAT_DESIGN,
        vec![
            demo_styles(19, now - 1300),
            MessageEntry::plain(
                20,
                TdMessageSender::User(ME_ID),
                "Night theme palette matches official tdesktop.",
                now - 1200,
            )
            .with_reactions(demo_reactions([3, 1])),
        ],
    );
    history.insert(
        CHAT_ARCHIVE,
        vec![
            MessageEntry::plain(
                30,
                TdMessageSender::User(300),
                "Archived release notes.",
                now - 7200,
            )
            .with_reactions(demo_reactions([12, 2])),
        ],
    );

    for &cid in history.keys() {
        sync_last_message(store, cid, &history);
    }
    store.set_open_chat_id_i64(CHAT_ALICE);
    load_chat_into_store(store, CHAT_ALICE, &history);
    history
}

fn sync_last_message(store: &Store, chat_id: i64, history: &HashMap<i64, Vec<MessageEntry>>) {
    let last = history.get(&chat_id).and_then(|v| v.last()).cloned();
    if let Some(chat) = store.chats().get_mut(&chat_id) {
        chat.last_message = last;
    }
}

pub(crate) fn load_chat_into_store(
    store: &Store,
    chat_id: i64,
    history: &HashMap<i64, Vec<MessageEntry>>,
) {
    store.clear_open_chat_messages();
    if let Some(msgs) = history.get(&chat_id) {
        store
            .open_chat_messages()
            .insert_messages(msgs.iter().cloned());
    }
}

#[cfg(feature = "sponsored-messages")]
fn demo_sponsored() -> Vec<tgrs_core::model::SponsoredMessage> {
    vec![tgrs_core::model::SponsoredMessage {
        message_id: 999_001,
        is_recommended: false,
        can_be_reported: true,
        title: "Telegram Tips".to_owned(),
        body: "Sample official sponsored message displayed in public channels.".to_owned(),
        button_text: "View Channel".to_owned(),
        sponsor_url: "https://t.me/TelegramTips".to_owned(),
        sponsor_info: "Official Telegram Ads (demo fixture)".to_owned(),
        additional_info: String::new(),
    }]
}

#[cfg(test)]
mod tests;
