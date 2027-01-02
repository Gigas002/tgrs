//! What every frontend asks of Telegram: each [`BackendCommand`] becomes TDLib requests,
//! desktop services (clipboard, file dialog, opening files) and [`BackendEvent`]s.
//!
//! Requests keep their order where it matters: what is sent (messages, edits, reactions,
//! read marks, drafts) in one queue, what is loaded into the open chat in another, and
//! changes to chats and settings in a third, so a long history load never holds up sending.

mod account;
mod chats;
mod history;
mod media;
mod messages;
pub mod queue;

use std::{
    path::PathBuf,
    sync::{Arc, Mutex, atomic::AtomicBool},
    time::Instant,
};

use tgrs_client::{Notification, Requests, store::Store};
use tokio::sync::mpsc::UnboundedSender;

use self::{messages::TypingNotice, queue::Queue};
use super::{
    outside::{self, OwnFiles},
    types::{BackendCommand, BackendEvent},
};
use crate::{
    notifier,
    settings::{Media, Notifications, SharedSettings},
    sound::{AlertSound, SoundPlayer, resolve_alert_sound},
    theme::sounds::Sounds,
};

/// The settings the backend reads.
#[derive(Debug, Clone)]
pub struct BackendConfig {
    /// `[notifications]`.
    pub notifications: Notifications,
    /// `[media]`.
    pub media: Media,
    /// Where media is saved.
    pub download_dir: PathBuf,
    /// Where configuration and theme files live (`$XDG_CONFIG_HOME/tgrs`).
    pub config_dir: PathBuf,
    /// What tgrs reads its settings from.
    pub files: OwnFiles,
    /// `[sounds]` from `theme.toml`.
    pub sounds: Sounds,
}

impl From<&SharedSettings> for BackendConfig {
    fn from(s: &SharedSettings) -> Self {
        Self {
            notifications: s.notifications.clone(),
            media: s.media,
            download_dir: s.app.download_dir.clone(),
            config_dir: s.config_dir.clone(),
            files: s.into(),
            sounds: s.theme.sounds.clone(),
        }
    }
}

/// What a store change touched, for frontends that redraw only that.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Changed {
    /// The chat list.
    pub sidebar: bool,
    /// The open chat.
    pub timeline: bool,
}

/// Runs commands for a signed-in client. Cheap to clone into background jobs.
#[derive(Debug, Clone)]
pub struct Backend {
    requests: Requests,
    store: Arc<Store>,
    config: Arc<BackendConfig>,
    events: UnboundedSender<BackendEvent>,
    /// What we send, in order.
    send: Queue,
    /// What is loaded into the open chat, in order.
    load: Queue,
    /// Changes to chats, the account and settings, in order.
    change: Queue,
    /// A read mark is waiting to be sent: it covers every message up to then, so a busy
    /// chat doesn't queue one per message ahead of ours.
    view_pending: Arc<AtomicBool>,
    /// The desktop's file dialog is open.
    dialog_open: Arc<AtomicBool>,
    typing: Arc<Mutex<TypingNotice>>,
    /// Every chat of the main list is loaded, and of the archive.
    all_chats: Arc<[AtomicBool; 2]>,
    /// Plays custom theme sounds (`[sounds]`) when built with `theme-sounds`.
    sound: SoundPlayer,
}

impl Backend {
    /// A backend over `requests`, reporting to `events`. Must be called on a Tokio runtime.
    pub fn new(
        requests: Requests,
        store: Arc<Store>,
        config: BackendConfig,
        events: UnboundedSender<BackendEvent>,
    ) -> Self {
        let sound = SoundPlayer::new(config.sounds.clone());
        Self {
            requests,
            store,
            config: Arc::new(config),
            events,
            send: Queue::start(),
            load: Queue::start(),
            change: Queue::start(),
            view_pending: Arc::default(),
            dialog_open: Arc::default(),
            typing: Arc::default(),
            all_chats: Arc::default(),
            sound,
        }
    }

    fn emit(&self, event: BackendEvent) {
        let _ = self.events.send(event);
    }

    fn status(&self, text: impl Into<String>) {
        self.emit(BackendEvent::Status(text.into(), false));
    }

    fn error(&self, text: impl Into<String>) {
        self.emit(BackendEvent::Status(text.into(), true));
    }

    fn changed(&self, sidebar: bool, timeline: bool) {
        self.emit(BackendEvent::StoreUpdated { sidebar, timeline });
    }

    /// Whether `chat_id` and `topic_id` are still what's open: answers for a chat left
    /// meanwhile are dropped.
    fn is_open(&self, chat_id: i64, topic_id: Option<i32>) -> bool {
        self.store.open_chat_id_i64() == chat_id && self.store.open_topic_id() == topic_id
    }

    /// Runs `command` in the background; what comes of it is reported as events.
    pub fn run(&self, command: BackendCommand) {
        let this = self.clone();
        match command {
            // Answered by the sign-in form before there is a backend
            BackendCommand::Auth(_) => {}

            BackendCommand::OpenChat(chat_id) => self.open_chat(chat_id),
            BackendCommand::SelectTopic(topic_id) => self.select_topic(topic_id),
            BackendCommand::LoadMoreHistory => self.load_more(history::Direction::Older),
            BackendCommand::LoadNewerHistory => self.load_more(history::Direction::Newer),
            BackendCommand::JumpToMessage(id) => {
                self.load.run(async move { this.jump_to(id).await });
            }
            BackendCommand::JumpNextUnreadMention(chat_id) => {
                self.load
                    .run(async move { this.next_mention(chat_id).await });
            }
            BackendCommand::JumpNextUnreadReaction(chat_id) => {
                self.load
                    .run(async move { this.next_reaction(chat_id).await });
            }
            BackendCommand::LoadPinnedMessages => {
                self.load.run(async move { this.load_pins().await });
            }
            BackendCommand::LoadSponsoredMessages(chat_id) => {
                self.load
                    .run(async move { this.load_sponsored(chat_id).await });
            }
            BackendCommand::ViewSponsoredMessage {
                chat_id,
                message_id,
            } => {
                self.send
                    .run(async move { this.view_sponsored(chat_id, message_id).await });
            }
            BackendCommand::ClickSponsoredMessage {
                chat_id,
                message_id,
                url,
            } => {
                tokio::spawn(async move {
                    this.click_sponsored(chat_id, message_id, url).await;
                });
            }
            BackendCommand::LoadTopics => {
                self.load.run(async move { this.load_topics().await });
            }
            BackendCommand::SearchMessages(query) => {
                self.load
                    .run(async move { this.search(query, Default::default()).await });
            }
            BackendCommand::SearchMessagesFiltered { query, filter } => {
                self.load
                    .run(async move { this.search(query, filter).await });
            }
            BackendCommand::SearchGlobalMessages(query) => {
                self.load.run(async move { this.search_all(query).await });
            }

            BackendCommand::ViewMessages => self.view_messages(),
            BackendCommand::Typing => self.typing(Instant::now()),
            BackendCommand::SetThemeSounds(sounds) => self.sound.set_sounds(sounds),
            BackendCommand::PlaySound(event) => self.sound.play(event),
            command @ (BackendCommand::SendMessage { .. }
            | BackendCommand::SendFiles { .. }
            | BackendCommand::SendSticker { .. }
            | BackendCommand::SendInlineResult { .. }
            | BackendCommand::SaveDraft { .. }
            | BackendCommand::SetReaction { .. }
            | BackendCommand::ReplaceMessageMedia { .. }
            | BackendCommand::DeleteMessages { .. }
            | BackendCommand::ForwardMessages { .. }) => self.queue_send(command),

            BackendCommand::QueryInlineBot {
                chat_id,
                bot_username,
                query,
                offset,
            } => {
                tokio::spawn(async move {
                    this.query_inline_bot(chat_id, bot_username, query, offset)
                        .await;
                });
            }

            command @ (BackendCommand::OpenUrl(_) | BackendCommand::OpenOwnFile(_)) => {
                tokio::spawn(async move {
                    if let Some(event) = outside::open(&command, &this.config.files).await {
                        this.emit(event);
                    }
                });
            }

            BackendCommand::OpenMedia(_)
            | BackendCommand::OpenMediaItem(_)
            | BackendCommand::SaveMedia(_)
            | BackendCommand::ResumeTransfer(..)
            | BackendCommand::EnsureFileDownloaded { .. }
            | BackendCommand::CopyText(_)
            | BackendCommand::CopyImage(_)
            | BackendCommand::ShowInFolder(_)
            | BackendCommand::PickFiles
            | BackendCommand::PasteAttachment
            | BackendCommand::PasteIfNoText => {
                tokio::spawn(async move { this.run_media(command).await });
            }

            command => {
                self.change
                    .run(async move { this.run_change(command).await });
            }
        }
    }

    /// Chats, the account and settings.
    async fn run_change(&self, command: BackendCommand) {
        match command {
            BackendCommand::PauseTransfer(_)
            | BackendCommand::CancelTransfer(_)
            | BackendCommand::ClearFinishedTransfers => self.run_media(command).await,
            BackendCommand::PinMessage { .. }
            | BackendCommand::CopyMessageLink { .. }
            | BackendCommand::LoadReactions { .. }
            | BackendCommand::Report(_)
            | BackendCommand::LoadStickerSets
            | BackendCommand::LoadStickerSet(_) => self.run_message(command).await,
            BackendCommand::Chat { .. }
            | BackendCommand::LoadMoreChats(_)
            | BackendCommand::LoadAlbum { .. }
            | BackendCommand::MovePinnedChat { .. }
            | BackendCommand::FindUsername(_)
            | BackendCommand::LoadProfile(_)
            | BackendCommand::CountSharedMedia(_)
            | BackendCommand::LoadSharedMedia { .. } => self.run_chat(command).await,
            command => self.run_account(command).await,
        }
    }

    /// Handles a change TDLib reported: shows notifications, keeps the open chat read, and
    /// tells what to redraw.
    pub fn notify(&self, notification: Notification) -> Changed {
        let (mut sidebar, mut timeline) = (false, false);
        match notification {
            Notification::ChatListChanged => sidebar = true,
            Notification::UnreadCountChanged(unread) => {
                sidebar = true;
                self.emit(BackendEvent::UnreadCount(unread));
            }
            Notification::OpenChatMessageAdded(_) => {
                timeline = true;
                self.view_messages();
            }
            Notification::OpenChatPinsChanged => {
                timeline = true;
                self.run(BackendCommand::LoadPinnedMessages);
            }
            Notification::OpenChatMessageChanged(_)
            | Notification::OpenChatActivityChanged
            | Notification::OpenChatTopicsChanged
            | Notification::TransferChanged(_) => timeline = true,
            Notification::NewMessage(alert) => {
                sidebar = true;
                let settings = &self.config.notifications;
                // The open chat's messages are on screen already
                if alert.chat_id == self.store.open_chat_id_i64() {
                    timeline = true;
                    self.sound.play_open_chat_alert(&alert);
                } else if settings.enabled
                    && !notifier::is_quiet(settings, jiff::ZonedDateTime::now().time())
                {
                    let sounds = self.sound.sounds();
                    let os_sound = match resolve_alert_sound(&alert, settings, &sounds) {
                        AlertSound::Theme { path, volume } => {
                            self.sound.play_file(path, volume);
                            None
                        }
                        AlertSound::Os(name) => Some(name),
                        AlertSound::Silent => None,
                    };
                    let events = self.events.clone();
                    notifier::show_with_sound(alert, settings, os_sound, move |chat_id| {
                        let _ = events.send(BackendEvent::OpenChat(chat_id));
                    });
                }
            }
            Notification::NewSignIn(alert) => self.emit(BackendEvent::NewSignIn(alert)),
            Notification::ConnectionStateChanged(state) => {
                self.emit(BackendEvent::ConnectionState(state));
            }
        }
        Changed { sidebar, timeline }
    }
}
