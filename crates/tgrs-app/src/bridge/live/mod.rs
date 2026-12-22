//! Tokio TDLib backend bridging `libtgrs::Client` and `tgrs-app` services to GPUI.

use std::{
    path::{Path, PathBuf},
    sync::Arc,
};

use crate::{
    config::CredentialStore,
    credentials::Keychain,
    file_chooser::{self, Answer},
    media, notifier, photo,
    settings::SharedSettings,
};
#[cfg(feature = "media-preview")]
use qrcode::Color as QrColor;
use qrcode::QrCode;
use tgrs_core::model::{TdMessageReplyToMessage, TransferPurpose, TransferState};
use tgrs_tdlib::{
    client::{Authenticator, Client, Login, Notification, Requests},
    store::Store,
    tdlib_rs::enums::ChatList,
};
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use super::types::{AuthAnswer, AuthPrompt, BackendCommand, BackendEvent};

/// Runs the `logout` subcommand headlessly using `libtgrs` + `tgrs-app` keychain.
pub fn run_logout(settings: &SharedSettings) -> Result<(), String> {
    let rt = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("failed to start runtime: {e}"))?;
    rt.block_on(async {
        let store = Arc::new(Store::default());
        let mut params = settings.telegram.clone();
        let mut keychain = open_keychain(settings.credentials)?;
        params.database_encryption_key =
            load_db_key(&mut keychain, settings.credentials, &params.database_dir)?;

        let mut client = Client::new(store, params);
        let (tx, _rx) = tokio::sync::mpsc::unbounded_channel();
        client.start(tx);
        client.set_logging(&settings.tdlib_log).await;
        client.log_out().await;
        client.join().await;
        forget_db_key(settings.credentials, &settings.telegram.database_dir);
        Ok(())
    })
}

/// Spawns a dedicated background Tokio runtime thread for TDLib (or offline demo).
pub fn spawn_backend(
    settings: SharedSettings,
    store: Arc<Store>,
    demo: bool,
) -> (
    UnboundedSender<BackendCommand>,
    UnboundedReceiver<BackendEvent>,
) {
    let (cmd_tx, cmd_rx) = tokio::sync::mpsc::unbounded_channel();
    let (ev_tx, ev_rx) = tokio::sync::mpsc::unbounded_channel();

    std::thread::Builder::new()
        .name("tgrs-backend".into())
        .spawn(move || {
            let rt = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(1)
                .enable_all()
                .build()
                .expect("failed to build Tokio runtime");
            rt.block_on(async move {
                if demo {
                    super::demo::run_demo_backend(store, cmd_rx, ev_tx).await;
                } else {
                    run_live_backend(settings, store, cmd_rx, ev_tx).await;
                }
            });
        })
        .expect("failed to spawn backend thread");

    (cmd_tx, ev_rx)
}

struct ChannelAuthenticator {
    ev_tx: UnboundedSender<BackendEvent>,
    answer_rx: std::sync::mpsc::Receiver<AuthAnswer>,
}

impl ChannelAuthenticator {
    fn ask(&mut self, prompt: AuthPrompt) -> AuthAnswer {
        let _ = self.ev_tx.send(BackendEvent::AuthPrompt(prompt));
        self.answer_rx
            .recv()
            .unwrap_or_else(|_| AuthAnswer::Text(String::new()))
    }
}

impl Authenticator for ChannelAuthenticator {
    fn login(&mut self) -> Login {
        match self.ask(AuthPrompt::Login) {
            AuthAnswer::QrCode => Login::QrCode,
            AuthAnswer::Phone(p) | AuthAnswer::Text(p) | AuthAnswer::Registration(p, _) => {
                Login::PhoneNumber(p)
            }
        }
    }

    fn code(&mut self) -> String {
        match self.ask(AuthPrompt::Code) {
            AuthAnswer::Text(s) | AuthAnswer::Phone(s) => s,
            _ => String::new(),
        }
    }

    fn email_address(&mut self) -> String {
        match self.ask(AuthPrompt::EmailAddress) {
            AuthAnswer::Text(s) | AuthAnswer::Phone(s) => s,
            _ => String::new(),
        }
    }

    fn email_code(&mut self) -> String {
        match self.ask(AuthPrompt::EmailCode) {
            AuthAnswer::Text(s) | AuthAnswer::Phone(s) => s,
            _ => String::new(),
        }
    }

    fn password(&mut self) -> String {
        match self.ask(AuthPrompt::Password) {
            AuthAnswer::Text(s) | AuthAnswer::Phone(s) => s,
            _ => String::new(),
        }
    }

    fn registration(&mut self) -> (String, String) {
        match self.ask(AuthPrompt::Registration) {
            AuthAnswer::Registration(first, last) => (first, last),
            AuthAnswer::Text(first) => (first, String::new()),
            _ => (String::new(), String::new()),
        }
    }

    fn confirm_link(&mut self, link: &str) {
        let qr_png = QrCode::new(link.as_bytes())
            .map(|code| render_qr_png(&code))
            .unwrap_or_default();
        let _ = self
            .ev_tx
            .send(BackendEvent::AuthPrompt(AuthPrompt::QrCode {
                link: link.to_owned(),
                qr_png,
            }));
    }

    fn report_error(&mut self, message: &str) {
        let _ = self.ev_tx.send(BackendEvent::AuthError(message.to_owned()));
    }
}

/// Renders a crisp high-DPI PNG of `code` (4-module white quiet zone, `#0E1621` modules).
fn render_qr_png(code: &QrCode) -> Vec<u8> {
    #[cfg(feature = "media-preview")]
    {
        let width = code.width();
        let quiet = 4usize;
        let scale = 8usize;
        let total = (width + quiet * 2) * scale;
        let mut img =
            image::RgbImage::from_pixel(total as u32, total as u32, image::Rgb([0xFF, 0xFF, 0xFF]));
        for (idx, color) in code.to_colors().into_iter().enumerate() {
            if color == QrColor::Dark {
                let mx = (idx % width) + quiet;
                let my = (idx / width) + quiet;
                for dy in 0..scale {
                    for dx in 0..scale {
                        img.put_pixel(
                            (mx * scale + dx) as u32,
                            (my * scale + dy) as u32,
                            image::Rgb([0x0E, 0x16, 0x21]),
                        );
                    }
                }
            }
        }
        let mut bytes = std::io::Cursor::new(Vec::new());
        if img.write_to(&mut bytes, image::ImageFormat::Png).is_ok() {
            return bytes.into_inner();
        }
    }
    let _ = code;
    Vec::new()
}

async fn run_live_backend(
    settings: SharedSettings,
    store: Arc<Store>,
    mut cmd_rx: UnboundedReceiver<BackendCommand>,
    ev_tx: UnboundedSender<BackendEvent>,
) {
    let mut params = settings.telegram.clone();
    let creds = settings.credentials;
    let db_dir = params.database_dir.clone();
    let (keychain, db_key) = match tokio::task::spawn_blocking(move || {
        let mut kc = open_keychain(creds)?;
        let key = load_db_key(&mut kc, creds, &db_dir)?;
        Ok::<_, String>((kc, key))
    })
    .await
    {
        Ok(Ok(pair)) => pair,
        Ok(Err(e)) => {
            let _ = ev_tx.send(BackendEvent::Status(e, true));
            return;
        }
        Err(e) => {
            let _ = ev_tx.send(BackendEvent::Status(
                format!("keychain task failed: {e}"),
                true,
            ));
            return;
        }
    };
    params.database_encryption_key = db_key;

    let mut client = Client::new(Arc::clone(&store), params);
    let (notify_tx, mut notify_rx) = tokio::sync::mpsc::unbounded_channel();
    client.start(notify_tx);
    client.set_logging(&settings.tdlib_log).await;

    let (auth_tx, auth_rx) = std::sync::mpsc::channel::<AuthAnswer>();
    let mut authenticator = ChannelAuthenticator {
        ev_tx: ev_tx.clone(),
        answer_rx: auth_rx,
    };

    let (stop_fwd_tx, mut stop_fwd_rx) = tokio::sync::oneshot::channel::<()>();
    let fwd_handle = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = &mut stop_fwd_rx => break,
                maybe_cmd = cmd_rx.recv() => match maybe_cmd {
                    Some(BackendCommand::Auth(ans)) => {
                        let _ = auth_tx.send(ans);
                    }
                    Some(_) => {}
                    None => break,
                }
            }
        }
        cmd_rx
    });

    client.authorize(&mut authenticator).await;
    let _ = stop_fwd_tx.send(());
    let mut cmd_rx = match fwd_handle.await {
        Ok(rx) => rx,
        Err(_) => return,
    };

    if !client.is_authorized() {
        let _ = ev_tx.send(BackendEvent::Status(
            "Telegram authorization failed".into(),
            true,
        ));
        return;
    }

    if !client.is_database_encrypted()
        && let Some(ref chain) = keychain
    {
        encrypt_db(
            &mut client,
            chain,
            settings.credentials,
            &settings.telegram.database_dir,
            &ev_tx,
        )
        .await;
    }

    let _ = ev_tx.send(BackendEvent::AuthPrompt(AuthPrompt::Ready));
    client.get_me().await;
    client.load_chats(ChatList::Main, 200).await;
    client.load_chats(ChatList::Archive, 100).await;
    if settings.privacy.appear_online {
        client.online().await;
    } else {
        client.offline().await;
    }
    if settings.notifications.enabled {
        client.enable_notifications().await;
    }
    if settings.media.trims_cache() {
        let req = client.requests();
        let max_size = settings.media.cache_max_size;
        let max_age = settings.media.cache_max_age;
        tokio::spawn(async move {
            let _ = req.trim_cache(max_size, max_age).await;
        });
    }
    let _ = ev_tx.send(BackendEvent::StoreUpdated {
        sidebar: true,
        timeline: true,
    });

    let requests = client.requests();
    let settings = Arc::new(settings);
    let mut flush_tick = tokio::time::interval(std::time::Duration::from_millis(40));
    flush_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut dirty_sidebar = false;
    let mut dirty_timeline = false;

    loop {
        tokio::select! {
            Some(notif) = notify_rx.recv() => {
                handle_notification(notif, &store, &settings, &ev_tx, &mut dirty_sidebar, &mut dirty_timeline);
            }
            Some(cmd) = cmd_rx.recv() => {
                dispatch_command(cmd, &requests, &store, &settings, &ev_tx);
            }
            _ = flush_tick.tick(), if dirty_sidebar || dirty_timeline => {
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: dirty_sidebar,
                    timeline: dirty_timeline,
                });
                dirty_sidebar = false;
                dirty_timeline = false;
            }
            else => break,
        }
    }

    client.close().await;
    client.join().await;
}

fn handle_notification(
    notif: Notification,
    store: &Arc<Store>,
    settings: &Arc<SharedSettings>,
    ev_tx: &UnboundedSender<BackendEvent>,
    dirty_sidebar: &mut bool,
    dirty_timeline: &mut bool,
) {
    match notif {
        Notification::ChatListChanged | Notification::UnreadCountChanged(_) => {
            *dirty_sidebar = true;
        }
        Notification::OpenChatMessageAdded(_)
        | Notification::OpenChatMessageChanged(_)
        | Notification::OpenChatPinsChanged
        | Notification::OpenChatActivityChanged
        | Notification::OpenChatTopicsChanged
        | Notification::TransferChanged(_) => {
            *dirty_timeline = true;
        }
        Notification::NewMessage(alert) => {
            *dirty_sidebar = true;
            if alert.chat_id == store.open_chat_id_i64() {
                *dirty_timeline = true;
            }
            if settings.notifications.enabled && alert.chat_id != store.open_chat_id_i64() {
                let now = jiff::ZonedDateTime::now().time();
                if !notifier::is_quiet(&settings.notifications, now) {
                    let ev_click = ev_tx.clone();
                    notifier::show(alert, &settings.notifications, move |_clicked| {
                        let _ = ev_click.send(BackendEvent::StoreUpdated {
                            sidebar: true,
                            timeline: false,
                        });
                    });
                }
            }
        }
        Notification::NewSignIn(alert) => {
            let _ = ev_tx.send(BackendEvent::Status(alert.text(), false));
        }
    }
}

fn dispatch_command(
    cmd: BackendCommand,
    requests: &Requests,
    store: &Arc<Store>,
    settings: &Arc<SharedSettings>,
    ev_tx: &UnboundedSender<BackendEvent>,
) {
    let req = requests.clone();
    let store = Arc::clone(store);
    let settings = Arc::clone(settings);
    let ev_tx = ev_tx.clone();

    tokio::spawn(async move {
        match cmd {
            BackendCommand::Auth(_) => {}
            BackendCommand::OpenChat(chat_id) => {
                store.set_open_chat_id_i64(chat_id);
                store.set_open_topic_id(None);
                store.clear_open_chat_messages();
                let is_forum = store.is_forum(chat_id);
                store.set_open_chat_is_forum(is_forum);
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
                if is_forum {
                    let (_, topics_res) =
                        tokio::join!(req.get_chat_history(chat_id), req.get_forum_topics(chat_id));
                    if let Ok(topics) = topics_res {
                        store.set_open_chat_topics(topics);
                    }
                    req.view_all_messages().await;
                    if let Ok(topics) = req.get_forum_topics(chat_id).await {
                        store.set_open_chat_topics(topics);
                    }
                } else {
                    req.get_chat_history(chat_id).await;
                    req.view_all_messages().await;
                }
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::LoadMoreHistory => {
                let chat_id = store.open_chat_id_i64();
                if chat_id != 0 && !store.is_history_loading() {
                    store.set_history_loading(true);
                    req.get_chat_history(chat_id).await;
                    store.set_history_loading(false);
                    let _ = ev_tx.send(BackendEvent::StoreUpdated {
                        sidebar: false,
                        timeline: true,
                    });
                }
            }
            BackendCommand::SelectTopic(topic_id) => {
                let chat_id = store.open_chat_id_i64();
                store.set_open_topic_id(topic_id);
                store.clear_open_chat_messages();
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
                if chat_id != 0 {
                    req.get_chat_history(chat_id).await;
                    req.view_all_messages().await;
                    if let Ok(topics) = req.get_forum_topics(chat_id).await {
                        store.set_open_chat_topics(topics);
                    }
                    let _ = ev_tx.send(BackendEvent::StoreUpdated {
                        sidebar: true,
                        timeline: true,
                    });
                }
            }
            BackendCommand::SendMessage {
                text,
                reply_to,
                edit_id,
                silent,
            } => {
                let text = text.trim().to_owned();
                if text.is_empty() {
                    return;
                }
                if let Some(msg_id) = edit_id {
                    match req.edit_message(msg_id, text).await {
                        Ok(()) => {
                            let _ =
                                ev_tx.send(BackendEvent::Status("Message edited".into(), false));
                        }
                        Err(e) => {
                            let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                        }
                    }
                } else {
                    store.set_send_silently(silent);
                    let chat_id = store.open_chat_id_i64();
                    let topic = store.open_send_topic();
                    let reply = reply_to.map(|message_id| TdMessageReplyToMessage {
                        chat_id,
                        message_id,
                    });
                    if chat_id != 0
                        && let Err(e) = req.send_message(text, chat_id, topic, reply).await
                    {
                        let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                    }
                }
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::DeleteMessages {
                chat_id,
                message_ids,
                revoke,
            } => {
                if !message_ids.is_empty() {
                    let count = message_ids.len();
                    req.delete_messages(chat_id, message_ids, revoke).await;
                    let _ = ev_tx.send(BackendEvent::Status(
                        format!("Deleted {count} message(s)"),
                        false,
                    ));
                    let _ = ev_tx.send(BackendEvent::StoreUpdated {
                        sidebar: true,
                        timeline: true,
                    });
                }
            }
            BackendCommand::PinMessage {
                chat_id,
                message_id,
                pin,
            } => match req.set_pinned(chat_id, message_id, pin).await {
                Ok(()) => {
                    let msg = if pin {
                        "Message pinned"
                    } else {
                        "Message unpinned"
                    };
                    let _ = ev_tx.send(BackendEvent::Status(msg.into(), false));
                }
                Err(e) => {
                    let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                }
            },
            BackendCommand::ForwardMessages {
                from_chat_id,
                to_chat_id,
                message_ids,
                send_copy,
            } => match req
                .forward_messages(to_chat_id, from_chat_id, message_ids, send_copy)
                .await
            {
                Ok(n) => {
                    let msg = if n == 0 {
                        if send_copy {
                            "Forwarded without author".to_owned()
                        } else {
                            "Forwarded".to_owned()
                        }
                    } else {
                        format!("Could not forward {n} message(s)")
                    };
                    let _ = ev_tx.send(BackendEvent::Status(msg, false));
                }
                Err(e) => {
                    let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                }
            },
            BackendCommand::CopyText(text) => {
                let res = tokio::task::spawn_blocking(move || {
                    let mut cb = arboard::Clipboard::new().map_err(|e| e.to_string())?;
                    cb.set_text(text).map_err(|e| e.to_string())
                })
                .await;
                match res {
                    Ok(Ok(())) => {
                        let _ =
                            ev_tx.send(BackendEvent::Status("Copied to clipboard".into(), false));
                    }
                    Ok(Err(e)) => {
                        let _ =
                            ev_tx.send(BackendEvent::Status(format!("Clipboard error: {e}"), true));
                    }
                    Err(e) => {
                        let _ =
                            ev_tx.send(BackendEvent::Status(format!("Clipboard error: {e}"), true));
                    }
                }
            }
            BackendCommand::LoadReactions {
                chat_id,
                message_id,
            } => match req.available_reactions(chat_id, message_id).await {
                Ok(emojis) => {
                    let _ = ev_tx.send(BackendEvent::ReactionsLoaded {
                        chat_id,
                        message_id,
                        emojis,
                    });
                }
                Err(e) => {
                    let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                }
            },
            BackendCommand::Report {
                chat_id,
                message_id,
                comment,
            } => {
                let ids: Vec<i64> = message_id.into_iter().collect();
                match req.report_chat(chat_id, "", ids, &comment).await {
                    Ok(_) => {
                        let _ =
                            ev_tx.send(BackendEvent::Status("Report submitted".to_owned(), false));
                    }
                    Err(e) => {
                        let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                    }
                }
            }
            BackendCommand::SetReaction {
                chat_id,
                message_id,
                emoji,
            } => {
                let chosen = store
                    .get_message(message_id)
                    .is_some_and(|m| m.reactions().iter().any(|r| r.emoji == emoji && r.chosen));
                if let Err(e) = req.set_reaction(chat_id, message_id, emoji, !chosen).await {
                    let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                }
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: false,
                    timeline: true,
                });
            }
            BackendCommand::CopyMessageLink {
                chat_id,
                message_id,
            } => match req.message_link(chat_id, message_id).await {
                Ok(link) => {
                    let _ = ev_tx.send(BackendEvent::Status(format!("Link: {link}"), false));
                }
                Err(e) => {
                    let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                }
            },
            BackendCommand::PickFiles => {
                let title = store
                    .name_of_open_chat_id()
                    .map_or_else(|| "Send files".to_owned(), |n| format!("Send files to {n}"));
                match file_chooser::pick_files(&title, || false).await {
                    Ok(Answer::Picked(paths)) if !paths.is_empty() => {
                        let strings = paths.iter().map(|p| p.display().to_string()).collect();
                        let _ = ev_tx.send(BackendEvent::FilesPicked(strings));
                    }
                    Ok(Answer::Picked(_) | Answer::Cancelled) => {}
                    Err(e) => {
                        let _ = ev_tx.send(BackendEvent::Status(e.to_string(), true));
                    }
                }
            }
            BackendCommand::PasteAttachment => {
                let res =
                    tokio::task::spawn_blocking(crate::attachment::clipboard_attachments).await;
                match res {
                    Ok(Ok(paths)) if !paths.is_empty() => {
                        let strings = paths.iter().map(|p| p.display().to_string()).collect();
                        let _ = ev_tx.send(BackendEvent::FilesPicked(strings));
                    }
                    Ok(Ok(_)) => {
                        let _ = ev_tx.send(BackendEvent::Status(
                            "Clipboard has no files or image".into(),
                            false,
                        ));
                    }
                    Ok(Err(e)) => {
                        let _ = ev_tx.send(BackendEvent::Status(e, true));
                    }
                    Err(e) => {
                        let _ = ev_tx.send(BackendEvent::Status(e.to_string(), true));
                    }
                }
            }
            BackendCommand::SendFiles {
                paths,
                send_as,
                caption,
            } => {
                let chat_id = store.open_chat_id_i64();
                if chat_id == 0 {
                    return;
                }
                let prepared =
                    tokio::task::spawn_blocking(move || photo::prepare(paths, send_as)).await;
                let Ok((paths, problems)) = prepared else {
                    return;
                };
                for p in problems {
                    let _ = ev_tx.send(BackendEvent::Status(p, true));
                }
                let topic = store.open_send_topic();
                let mut first_caption = Some(caption);
                for group in tgrs_tdlib::client::send_groups(&paths, send_as) {
                    let group_caption = first_caption.take().unwrap_or_default();
                    let res = if group.len() > 1 {
                        req.send_album(group, group_caption, chat_id, topic.clone(), None, send_as)
                            .await
                            .map(|_| ())
                    } else if let Some(one) = group.into_iter().next() {
                        req.send_file(one, group_caption, chat_id, topic.clone(), None, send_as)
                            .await
                            .map(|_| ())
                    } else {
                        Ok(())
                    };
                    if let Err(e) = res {
                        let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                    }
                }
            }
            BackendCommand::OpenMedia(msg_id) => {
                let Some(media) = store
                    .open_chat_messages()
                    .get_message(msg_id)
                    .and_then(|m| m.media().cloned())
                else {
                    return;
                };
                store.start_transfer(&media, TransferPurpose::Open);
                match req.files().download(media.file.id).await {
                    Ok(path) => {
                        store.set_transfer_state(media.file.id, TransferState::Done);
                        if let Err(e) = media::open_with_default_app(Path::new(&path)).await {
                            let _ = ev_tx.send(BackendEvent::Status(e.to_string(), true));
                        }
                    }
                    Err(e) => {
                        store.set_transfer_state(
                            media.file.id,
                            TransferState::Failed(e.message.clone()),
                        );
                        let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                    }
                }
            }
            BackendCommand::OpenMediaItem(media) => {
                store.start_transfer(&media, TransferPurpose::Open);
                match req.files().download(media.file.id).await {
                    Ok(path) => {
                        store.set_transfer_state(media.file.id, TransferState::Done);
                        if let Err(e) = media::open_with_default_app(Path::new(&path)).await {
                            let _ = ev_tx.send(BackendEvent::Status(e.to_string(), true));
                        }
                    }
                    Err(e) => {
                        store.set_transfer_state(
                            media.file.id,
                            TransferState::Failed(e.message.clone()),
                        );
                        let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                    }
                }
            }
            BackendCommand::LoadSharedMedia {
                chat_id,
                filter,
                from_message_id,
            } => {
                let topic = if store.open_chat_id_i64() == chat_id {
                    store.open_message_topic()
                } else {
                    None
                };
                match req
                    .search_shared_media(chat_id, topic, filter, from_message_id, 50)
                    .await
                {
                    Ok(items) => {
                        let _ = ev_tx.send(BackendEvent::SharedMediaLoaded {
                            chat_id,
                            filter,
                            items,
                            append: from_message_id != 0,
                        });
                    }
                    Err(e) => {
                        let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                    }
                }
            }
            BackendCommand::SaveMedia(msg_id) => {
                let Some(media) = store
                    .open_chat_messages()
                    .get_message(msg_id)
                    .and_then(|m| m.media().cloned())
                else {
                    return;
                };
                store.start_transfer(&media, TransferPurpose::Save);
                match req.files().download(media.file.id).await {
                    Ok(path) => {
                        match media::save_to_dir(
                            Path::new(&path),
                            &settings.app.download_dir,
                            &media.suggested_file_name(),
                        ) {
                            Ok(saved) => {
                                store.set_transfer_state(media.file.id, TransferState::Done);
                                let _ = ev_tx.send(BackendEvent::Status(
                                    format!("Saved to {}", saved.display()),
                                    false,
                                ));
                            }
                            Err(e) => {
                                store.set_transfer_state(
                                    media.file.id,
                                    TransferState::Failed(e.to_string()),
                                );
                                let _ = ev_tx.send(BackendEvent::Status(e.to_string(), true));
                            }
                        }
                    }
                    Err(e) => {
                        store.set_transfer_state(
                            media.file.id,
                            TransferState::Failed(e.message.clone()),
                        );
                        let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                    }
                }
            }
            BackendCommand::OpenUrl(target) => {
                let Some(url) = media::link_url(&target) else {
                    return;
                };
                if let Err(e) = media::open_url(&url).await {
                    let _ = ev_tx.send(BackendEvent::Status(e.to_string(), true));
                }
            }
            BackendCommand::EnsureFileDownloaded { file_id, path } => {
                let local = if !path.is_empty() && Path::new(&path).is_file() {
                    path
                } else {
                    match req.files().download(file_id).await {
                        Ok(p) => p,
                        Err(_) => return,
                    }
                };
                let _ = ev_tx.send(BackendEvent::FileReady {
                    file_id,
                    path: PathBuf::from(local),
                });
            }
            BackendCommand::EnsureAnimationReady { file_id, path } => {
                let local = if !path.is_empty() && Path::new(&path).is_file() {
                    path
                } else {
                    match req.files().download(file_id).await {
                        Ok(p) => p,
                        Err(_) => return,
                    }
                };
                let src = PathBuf::from(&local);
                let is_native_anim = src.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("gif") || ext.eq_ignore_ascii_case("webp")
                });
                if is_native_anim {
                    let _ = ev_tx.send(BackendEvent::FileReady { file_id, path: src });
                    return;
                }
                if let Some(webp) = transcode_animation_to_webp(file_id, src).await {
                    let _ = ev_tx.send(BackendEvent::FileReady {
                        file_id,
                        path: webp,
                    });
                }
            }
            BackendCommand::SearchMessages(query) => {
                let chat_id = store.open_chat_id_i64();
                if chat_id == 0 {
                    return;
                }
                let topic = store.open_message_topic();
                if let Ok(results) = req.search_chat_messages(chat_id, topic, query, 50).await {
                    let _ = ev_tx.send(BackendEvent::SearchResults(results));
                }
            }
            BackendCommand::SearchGlobalMessages(query) => {
                let trimmed = query.trim().to_owned();
                if trimmed.is_empty() {
                    let _ = ev_tx.send(BackendEvent::GlobalSearchResults(Vec::new()));
                    return;
                }
                match req.search_global_messages(trimmed, 50).await {
                    Ok(raw) => {
                        let hits = raw
                            .into_iter()
                            .map(|(chat_id, message)| {
                                let chat_title = store
                                    .chat_state(chat_id)
                                    .map(|c| c.title)
                                    .unwrap_or_else(|| format!("Chat #{chat_id}"));
                                tgrs_core::model::GlobalSearchHit {
                                    chat_id,
                                    chat_title,
                                    message,
                                }
                            })
                            .collect();
                        let _ = ev_tx.send(BackendEvent::GlobalSearchResults(hits));
                    }
                    Err(e) => {
                        let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                    }
                }
            }
            BackendCommand::JumpNextUnreadMention(chat_id) => {
                let topic = if store.open_chat_id_i64() == chat_id {
                    store.open_message_topic()
                } else {
                    None
                };
                match req.next_unread_mention(chat_id, topic).await {
                    Ok(Some(msg)) => {
                        let mid = msg.id();
                        if store.open_chat_id_i64() == chat_id
                            && store.open_chat_messages().get_message(mid).is_none()
                        {
                            store.open_chat_messages().insert_messages([msg]);
                            let _ = ev_tx.send(BackendEvent::StoreUpdated {
                                sidebar: false,
                                timeline: true,
                            });
                        }
                        let _ = ev_tx.send(BackendEvent::JumpToMessage {
                            chat_id,
                            message_id: mid,
                        });
                    }
                    Ok(None) => {
                        let _ =
                            ev_tx.send(BackendEvent::Status("No unread mentions".into(), false));
                    }
                    Err(e) => {
                        let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                    }
                }
            }
            BackendCommand::LoadPinnedMessages(chat_id) => {
                let topic = store.open_message_topic();
                let pinned = req.fetch_all_pinned_messages(chat_id, topic).await;
                store.set_open_chat_pinned(pinned.clone());
                let _ = ev_tx.send(BackendEvent::PinnedLoaded(pinned));
            }
            BackendCommand::LoadTopics(chat_id) => {
                if let Ok(topics) = req.get_forum_topics(chat_id).await {
                    store.set_open_chat_topics(topics);
                    let _ = ev_tx.send(BackendEvent::StoreUpdated {
                        sidebar: true,
                        timeline: true,
                    });
                }
            }
            BackendCommand::LoadStickerSets => {
                if let Ok(sets) = req.get_sticker_sets().await {
                    let _ = ev_tx.send(BackendEvent::StickerSetsLoaded(sets));
                }
            }
            BackendCommand::LoadStickerSet(set_id) => {
                if let Ok(set) = req.get_sticker_set(set_id).await {
                    let _ = ev_tx.send(BackendEvent::StickerSetLoaded(set));
                }
            }
            BackendCommand::SendSticker { chat_id, sticker } => {
                let topic = store.open_send_topic();
                if let Err(e) = req.send_sticker(&sticker, chat_id, topic, None).await {
                    let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                }
            }
            BackendCommand::ToggleMute(chat_id) => {
                if let Some(st) = store.chat_state(chat_id) {
                    let _ = req.set_chat_muted(chat_id, !st.is_muted).await;
                }
            }
            BackendCommand::TogglePinChat(chat_id) => {
                if let Some(st) = store.chat_state(chat_id) {
                    let _ = req.set_chat_pinned(chat_id, !st.is_pinned).await;
                }
            }
            BackendCommand::MovePinnedChat { chat_id, up } => {
                let archived = store.is_archived(chat_id);
                let pinned = store.pinned_chat_ids(archived);
                match tgrs_core::model::move_pinned(&pinned, chat_id, up) {
                    Ok(reordered) => {
                        if let Err(e) = req.set_pinned_chats(archived, reordered).await {
                            let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                        }
                    }
                    Err(e) => {
                        let _ = ev_tx.send(BackendEvent::Status(format!("{e:?}"), false));
                    }
                }
            }
            BackendCommand::ToggleArchive(chat_id) => {
                if let Some(st) = store.chat_state(chat_id) {
                    let _ = req.set_chat_archived(chat_id, !st.is_archived).await;
                }
            }
            BackendCommand::ToggleRead(chat_id) => {
                if let Some(st) = store.chat_state(chat_id) {
                    let _ = req
                        .set_chat_read(chat_id, !st.is_unread, st.last_message_id)
                        .await;
                }
            }
            BackendCommand::ClearHistory {
                chat_id,
                for_everyone,
            } => {
                let _ = req.clear_chat_history(chat_id, for_everyone).await;
                if store.open_chat_id_i64() == chat_id {
                    store.clear_open_chat_messages();
                }
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::LeaveChat(chat_id) => {
                let _ = req.delete_chat(chat_id).await;
                if store.open_chat_id_i64() == chat_id {
                    store.set_open_chat_id_i64(0);
                    store.clear_open_chat_messages();
                }
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            BackendCommand::ToggleBlock(chat_id) => {
                if let Some(st) = store.chat_state(chat_id) {
                    let _ = req
                        .set_sender_blocked(
                            tgrs_core::model::TdMessageSender::Chat(chat_id),
                            !st.is_blocked,
                        )
                        .await;
                }
            }
            BackendCommand::FindUsername(username) => {
                let clean = username.trim().trim_start_matches('@');
                match req.search_public_chat(clean).await {
                    Ok(cid) => {
                        store.set_open_chat_id_i64(cid);
                        store.clear_open_chat_messages();
                        req.get_chat_history(cid).await;
                        let _ = ev_tx.send(BackendEvent::StoreUpdated {
                            sidebar: true,
                            timeline: true,
                        });
                    }
                    Err(e) => {
                        let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                    }
                }
            }
            BackendCommand::LoadProfile(chat_id) => {
                let _ = req.load_profile(chat_id).await;
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: false,
                    timeline: true,
                });
            }
            BackendCommand::SaveProfile(change) => match req.change_profile(&change).await {
                Ok(()) => {
                    let _ = ev_tx.send(BackendEvent::Status("Profile updated".into(), false));
                }
                Err(e) => {
                    let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                }
            },
            BackendCommand::LoadSessions => {
                if let Ok(sessions) = req.active_sessions().await {
                    let _ = ev_tx.send(BackendEvent::SessionsLoaded(sessions));
                }
            }
            BackendCommand::TerminateSession(id) => {
                if req.terminate_session(id).await.is_ok()
                    && let Ok(sessions) = req.active_sessions().await
                {
                    let _ = ev_tx.send(BackendEvent::SessionsLoaded(sessions));
                }
            }
            BackendCommand::TerminateAllOtherSessions => {
                if req.terminate_other_sessions().await.is_ok()
                    && let Ok(sessions) = req.active_sessions().await
                {
                    let _ = ev_tx.send(BackendEvent::SessionsLoaded(sessions));
                }
            }
            BackendCommand::LoadStorage => {
                if let Ok(usage) = req.storage_usage().await {
                    let _ = ev_tx.send(BackendEvent::StorageLoaded(usage));
                }
            }
            BackendCommand::ClearCache(chat_id) => {
                if req.clear_cache(chat_id).await.is_ok()
                    && let Ok(usage) = req.storage_usage().await
                {
                    let _ = ev_tx.send(BackendEvent::StorageLoaded(usage));
                }
            }
            BackendCommand::ToggleTransfer(file_id) => {
                let paused = store
                    .transfers()
                    .into_iter()
                    .find(|t| t.file_id == file_id)
                    .is_some_and(|t| matches!(t.state, TransferState::Paused));
                if paused {
                    let _ = req.files().download(file_id).await;
                } else {
                    let _ = req.files().cancel(file_id).await;
                    store.set_transfer_state(file_id, TransferState::Paused);
                }
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: false,
                    timeline: true,
                });
            }
            BackendCommand::CancelTransfer(file_id) => {
                let _ = req.files().cancel(file_id).await;
                store.set_transfer_state(file_id, TransferState::Cancelled);
                let _ = ev_tx.send(BackendEvent::StoreUpdated {
                    sidebar: false,
                    timeline: true,
                });
            }
            BackendCommand::LoadBlocked => {
                if let Ok(blocked) = req.blocked_senders().await {
                    let _ = ev_tx.send(BackendEvent::BlockedLoaded(blocked));
                }
            }
            BackendCommand::UnblockSender(sender) => {
                if req.set_sender_blocked(sender, false).await.is_ok()
                    && let Ok(blocked) = req.blocked_senders().await
                {
                    let _ = ev_tx.send(BackendEvent::BlockedLoaded(blocked));
                }
            }
            BackendCommand::LoadPrivacy => {
                if let Ok(settings) = req.privacy_settings().await {
                    let _ = ev_tx.send(BackendEvent::PrivacyLoaded(settings));
                }
            }
            BackendCommand::SetShowReadDate(show) => {
                if req.set_show_read_date(show).await.is_ok()
                    && let Ok(settings) = req.privacy_settings().await
                {
                    let _ = ev_tx.send(BackendEvent::PrivacyLoaded(settings));
                }
            }
            BackendCommand::SetPrivacyRules(setting, rules) => {
                if req.set_privacy_rules(setting, &rules).await.is_ok()
                    && let Ok(settings) = req.privacy_settings().await
                {
                    let _ = ev_tx.send(BackendEvent::PrivacyLoaded(settings));
                }
            }
            BackendCommand::LoadNotificationSettings(chat_id) => {
                if let Ok(settings) = req.notification_settings(chat_id).await {
                    let _ = ev_tx.send(BackendEvent::NotificationSettingsLoaded(settings));
                }
            }
            BackendCommand::SetNotificationOption(target, option, value) => {
                let _ = req
                    .set_notification_option(target, option, Some(value))
                    .await;
                let chat_id = match target {
                    tgrs_core::model::NotificationTarget::Chat(cid) => Some(cid),
                    tgrs_core::model::NotificationTarget::Scope(_) => None,
                };
                if let Ok(settings) = req.notification_settings(chat_id).await {
                    let _ = ev_tx.send(BackendEvent::NotificationSettingsLoaded(settings));
                }
            }
            BackendCommand::SaveDraft { chat_id, text } => {
                let topic_id = store.open_topic_id();
                let _ = req.set_draft(chat_id, topic_id, &text).await;
            }
            BackendCommand::QueryInlineBot {
                chat_id,
                bot_username,
                query,
                offset,
            } => match req
                .query_inline_bot(chat_id, &bot_username, &query, &offset)
                .await
            {
                Ok(resp) => {
                    let _ = ev_tx.send(BackendEvent::InlineResultsLoaded(resp));
                }
                Err(e) => {
                    let _ = ev_tx.send(BackendEvent::InlineQueryFailed {
                        bot_username,
                        query,
                        message: e.message,
                    });
                }
            },
            BackendCommand::SendInlineResult {
                chat_id,
                query_id,
                result_id,
                reply_to,
                silent,
            } => {
                store.set_send_silently(silent);
                let topic = store.open_send_topic();
                let reply = reply_to.map(|message_id| TdMessageReplyToMessage {
                    chat_id,
                    message_id,
                });
                if let Err(e) = req
                    .send_inline_query_result(chat_id, topic, reply, query_id, result_id)
                    .await
                {
                    let _ = ev_tx.send(BackendEvent::Status(e.message, true));
                }
            }
        }
    });
}

fn open_keychain(store: CredentialStore) -> Result<Option<Keychain>, String> {
    match store {
        CredentialStore::Plain => Ok(None),
        CredentialStore::Keychain => Keychain::system().map(Some).map_err(|e| e.to_string()),
        CredentialStore::Auto => match Keychain::system() {
            Ok(k) => Ok(Some(k)),
            Err(e) => {
                tracing::warn!("keychain unavailable, TDLib database stays unencrypted: {e}");
                Ok(None)
            }
        },
    }
}

fn load_db_key(
    keychain: &mut Option<Keychain>,
    store: CredentialStore,
    database_dir: &Path,
) -> Result<String, String> {
    let Some(chain) = keychain.as_ref() else {
        return Ok(String::new());
    };
    match chain.load_database_key(database_dir) {
        Ok(key) => Ok(key.unwrap_or_default()),
        Err(e) if store == CredentialStore::Keychain => Err(e.to_string()),
        Err(e) => {
            tracing::warn!("failed to read DB key from keychain: {e}");
            *keychain = None;
            Ok(String::new())
        }
    }
}

async fn encrypt_db(
    client: &mut Client,
    keychain: &Keychain,
    store: CredentialStore,
    database_dir: &Path,
    ev_tx: &UnboundedSender<BackendEvent>,
) {
    #[cfg(feature = "keychain")]
    {
        let key = match crate::credentials::generate_database_key() {
            Ok(k) => k,
            Err(e) => {
                let _ = ev_tx.send(BackendEvent::Status(format!("keychain error: {e}"), true));
                return;
            }
        };
        if let Err(e) = keychain.save_database_key(database_dir, &key) {
            if store == CredentialStore::Keychain {
                let _ = ev_tx.send(BackendEvent::Status(format!("keychain error: {e}"), true));
            }
            return;
        }
        if let Err(e) = client.set_database_encryption_key(key).await {
            let _ = keychain.delete_database_key(database_dir);
            let _ = ev_tx.send(BackendEvent::Status(e.message, true));
        }
    }
    #[cfg(not(feature = "keychain"))]
    let _ = (client, keychain, store, database_dir, ev_tx);
}

fn forget_db_key(store: CredentialStore, database_dir: &Path) {
    if store == CredentialStore::Plain {
        return;
    }
    if let Ok(chain) = Keychain::system() {
        let _ = chain.delete_database_key(database_dir);
    }
}

fn gif_cache_dir() -> PathBuf {
    if let Some(xdg) = std::env::var_os("XDG_CACHE_HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(xdg).join("tgrs").join("gifs");
    }
    if let Some(home) = std::env::var_os("HOME").filter(|v| !v.is_empty()) {
        return PathBuf::from(home).join(".cache").join("tgrs").join("gifs");
    }
    std::env::temp_dir().join("tgrs-gifs")
}

/// Transcodes a Telegram MP4/WebM animation ("GIF") into a cached animated WebP
/// so GPUI's native `WebPDecoder` plays it smoothly on the GPU.
async fn transcode_animation_to_webp(file_id: i32, src: PathBuf) -> Option<PathBuf> {
    static SEM: std::sync::OnceLock<Arc<tokio::sync::Semaphore>> = std::sync::OnceLock::new();
    let cache_dir = gif_cache_dir();
    let dst = cache_dir.join(format!("{file_id}.webp"));
    if dst.is_file() {
        return Some(dst);
    }
    let sem = Arc::clone(SEM.get_or_init(|| Arc::new(tokio::sync::Semaphore::new(1))));
    let _permit = sem.acquire_owned().await.ok()?;
    if dst.is_file() {
        return Some(dst);
    }
    tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&cache_dir).ok()?;
        let tmp = cache_dir.join(format!("{file_id}.tmp.webp"));
        let status = std::process::Command::new("ffmpeg")
            .args(["-y", "-loglevel", "error", "-i"])
            .arg(&src)
            .args([
                "-vf",
                "fps=12,scale='min(256,iw)':-2:flags=lanczos",
                "-c:v",
                "libwebp_anim",
                "-loop",
                "0",
                "-quality",
                "72",
                "-an",
            ])
            .arg(&tmp)
            .status()
            .ok()?;
        if status.success() && tmp.is_file() {
            std::fs::rename(&tmp, &dst).ok()?;
            Some(dst)
        } else {
            let _ = std::fs::remove_file(&tmp);
            None
        }
    })
    .await
    .ok()
    .flatten()
}
