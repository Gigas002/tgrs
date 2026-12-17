//! Tokio backend bridging `libtgrs::Client` and `tgrs-app` services to Xilem's
//! `MessageProxy<GuiEvent>`.

pub mod demo;

use std::{path::Path, sync::Arc};

use qrcode::{Color as QrColor, QrCode};
use tgrs_app::{
    config::CredentialStore,
    credentials::Keychain,
    file_chooser::{self, Answer},
    media, notifier, photo,
    settings::SharedSettings,
};
use tgrs_core::model::{TdMessageReplyToMessage, TransferPurpose, TransferState};
use tgrs_tdlib::{
    client::{Authenticator, Client, Login, Notification, Requests},
    store::Store,
    tdlib_rs::enums::ChatList,
};
use tokio::sync::mpsc::UnboundedReceiver;
use xilem::{Blob, ImageBrush, ImageFormat, core::MessageProxy, peniko::ImageData};

use crate::state::{AuthAnswer, AuthPrompt, GuiCommand, GuiEvent};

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

/// Interactive TDLib authenticator backed by Xilem's UI thread.
pub struct GuiAuthenticator {
    proxy: MessageProxy<GuiEvent>,
    answer_rx: std::sync::mpsc::Receiver<AuthAnswer>,
}

impl GuiAuthenticator {
    fn ask(&mut self, prompt: AuthPrompt) -> AuthAnswer {
        let _ = self.proxy.message(GuiEvent::AuthPrompt(prompt));
        self.answer_rx
            .recv()
            .unwrap_or_else(|_| AuthAnswer::Text(String::new()))
    }
}

impl Authenticator for GuiAuthenticator {
    fn login(&mut self) -> Login {
        match self.ask(AuthPrompt::Login) {
            AuthAnswer::QrCode => Login::QrCode,
            AuthAnswer::Phone(p) | AuthAnswer::Text(p) => Login::PhoneNumber(p),
            AuthAnswer::Registration(p, _) => Login::PhoneNumber(p),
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
        let qr_svg = QrCode::new(link.as_bytes())
            .map(|code| render_qr_svg(&code))
            .unwrap_or_default();
        let _ = self.proxy.message(GuiEvent::AuthPrompt(AuthPrompt::QrCode {
            link: link.to_owned(),
            qr_svg,
        }));
    }

    fn report_error(&mut self, message: &str) {
        let _ = self.proxy.message(GuiEvent::AuthError(message.to_owned()));
    }
}

/// Renders a [`QrCode`] into a crisp vector SVG with a 4-module white quiet zone.
fn render_qr_svg(code: &QrCode) -> String {
    use std::fmt::Write as _;

    let width = code.width();
    let quiet = 4usize;
    let total = width + quiet * 2;
    let mut path = String::with_capacity(width * width * 8);
    for (idx, color) in code.to_colors().into_iter().enumerate() {
        if color == QrColor::Dark {
            let x = (idx % width) + quiet;
            let y = (idx / width) + quiet;
            let _ = write!(path, "M{x} {y}h1v1h-1z");
        }
    }
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {total} {total}" shape-rendering="crispEdges"><rect width="{total}" height="{total}" fill="#FFFFFF"/><path d="{path}" fill="#0E1621"/></svg>"##
    )
}

/// Main async backend loop spawned inside Xilem's Tokio runtime via `xilem::view::task`.
pub async fn run_backend(
    settings: SharedSettings,
    store: Arc<Store>,
    mut cmd_rx: UnboundedReceiver<GuiCommand>,
    proxy: MessageProxy<GuiEvent>,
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
            let _ = proxy.message(GuiEvent::Status(e, true));
            return;
        }
        Err(e) => {
            let _ = proxy.message(GuiEvent::Status(format!("keychain task failed: {e}"), true));
            return;
        }
    };
    params.database_encryption_key = db_key;

    let mut client = Client::new(Arc::clone(&store), params);
    let (notify_tx, mut notify_rx) = tokio::sync::mpsc::unbounded_channel();
    // `client.start` must run before `set_logging().await` because `set_logging`
    // awaits a response from the `tdlib_rs::receive()` loop spawned by `start`.
    client.start(notify_tx);
    client.set_logging(&settings.tdlib_log).await;

    // Channel forwarding UI auth answers to the blocking Authenticator impl.
    let (auth_tx, auth_rx) = std::sync::mpsc::channel::<AuthAnswer>();
    let mut authenticator = GuiAuthenticator {
        proxy: proxy.clone(),
        answer_rx: auth_rx,
    };

    // Forward `GuiCommand::Auth` on its own task so blocking `answer_rx.recv()`
    // inside `GuiAuthenticator` can never starve `cmd_rx.recv()`.
    let (stop_fwd_tx, mut stop_fwd_rx) = tokio::sync::oneshot::channel::<()>();
    let fwd_handle = tokio::spawn(async move {
        loop {
            tokio::select! {
                _ = &mut stop_fwd_rx => break,
                maybe_cmd = cmd_rx.recv() => match maybe_cmd {
                    Some(GuiCommand::Auth(ans)) => {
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
        let _ = proxy.message(GuiEvent::Status(
            "Telegram authorization failed".into(),
            true,
        ));
        return;
    }

    // Encrypt the TDLib database if requested and still unencrypted.
    if !client.is_database_encrypted()
        && let Some(ref chain) = keychain
    {
        encrypt_db(
            &mut client,
            chain,
            settings.credentials,
            &settings.telegram.database_dir,
            &proxy,
        )
        .await;
    }

    let _ = proxy.message(GuiEvent::AuthPrompt(AuthPrompt::Ready));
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
    let _ = proxy.message(GuiEvent::StoreUpdated {
        sidebar: true,
        timeline: true,
    });

    let requests = client.requests();
    let settings = Arc::new(settings);

    // Coalesce rapid bursts of TDLib updates (chat list, typing, read receipts,
    // file progress) into at most ~25 UI refreshes/sec so Xilem stays snappy on
    // large real accounts.
    let mut flush_tick = tokio::time::interval(std::time::Duration::from_millis(40));
    flush_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut anim_tick = tokio::time::interval(std::time::Duration::from_millis(80));
    anim_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    let mut dirty_sidebar = false;
    let mut dirty_timeline = false;

    loop {
        tokio::select! {
            Some(notif) = notify_rx.recv() => {
                handle_notification(
                    notif,
                    &store,
                    &settings,
                    &proxy,
                    &mut dirty_sidebar,
                    &mut dirty_timeline,
                );
            }
            Some(cmd) = cmd_rx.recv() => {
                dispatch_command(cmd, &requests, &store, &settings, &proxy);
            }
            _ = flush_tick.tick(), if dirty_sidebar || dirty_timeline => {
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: dirty_sidebar,
                    timeline: dirty_timeline,
                });
                dirty_sidebar = false;
                dirty_timeline = false;
            }
            _ = anim_tick.tick() => {
                let _ = proxy.message(GuiEvent::AnimationTick);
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
    proxy: &MessageProxy<GuiEvent>,
    dirty_sidebar: &mut bool,
    dirty_timeline: &mut bool,
) {
    match notif {
        Notification::ChatListChanged | Notification::UnreadCountChanged(_) => {
            *dirty_sidebar = true;
        }
        Notification::OpenChatMessageAdded(_)
        | Notification::OpenChatMessageChanged(_)
        | Notification::OpenChatPinsChanged => {
            *dirty_timeline = true;
        }
        Notification::OpenChatActivityChanged
        | Notification::OpenChatTopicsChanged
        | Notification::TransferChanged(_) => {
            // Lightweight header/overlay update; does not require rebuilding the sidebar.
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
                    let proxy_click = proxy.clone();
                    notifier::show(alert, &settings.notifications, move |_clicked_chat| {
                        let _ = proxy_click.message(GuiEvent::StoreUpdated {
                            sidebar: true,
                            timeline: false,
                        });
                    });
                }
            }
        }
        Notification::NewSignIn(alert) => {
            let _ = proxy.message(GuiEvent::Status(alert.text(), false));
        }
    }
}

fn dispatch_command(
    cmd: GuiCommand,
    requests: &Requests,
    store: &Arc<Store>,
    settings: &Arc<SharedSettings>,
    proxy: &MessageProxy<GuiEvent>,
) {
    let req = requests.clone();
    let store = Arc::clone(store);
    let settings = Arc::clone(settings);
    let proxy = proxy.clone();

    tokio::spawn(async move {
        match cmd {
            GuiCommand::Auth(_) => {}
            GuiCommand::OpenChat(chat_id) => {
                store.set_open_chat_id_i64(chat_id);
                store.set_open_topic_id(None);
                store.clear_open_chat_messages();
                let is_forum = store.is_forum(chat_id);
                store.set_open_chat_is_forum(is_forum);
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
                req.get_chat_history(chat_id).await;
                req.view_all_messages().await;
                if is_forum && let Ok(topics) = req.get_forum_topics(chat_id).await {
                    store.set_open_chat_topics(topics);
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::LoadMoreHistory => {
                let chat_id = store.open_chat_id_i64();
                if chat_id != 0 && !store.is_history_loading() {
                    store.set_history_loading(true);
                    req.get_chat_history(chat_id).await;
                    store.set_history_loading(false);
                    let _ = proxy.message(GuiEvent::StoreUpdated {
                        sidebar: true,
                        timeline: true,
                    });
                }
            }
            GuiCommand::SelectTopic(topic_id) => {
                let chat_id = store.open_chat_id_i64();
                store.set_open_topic_id(topic_id);
                store.clear_open_chat_messages();
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
                if chat_id != 0 {
                    req.get_chat_history(chat_id).await;
                    let _ = proxy.message(GuiEvent::StoreUpdated {
                        sidebar: true,
                        timeline: true,
                    });
                }
            }
            GuiCommand::SendMessage {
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
                            let _ = proxy.message(GuiEvent::Status("Message edited".into(), false));
                        }
                        Err(e) => {
                            let _ = proxy.message(GuiEvent::Status(
                                format!("Edit failed: {}", e.message),
                                true,
                            ));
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
                        let _ = proxy.message(GuiEvent::Status(
                            format!("Send failed: {}", e.message),
                            true,
                        ));
                    }
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::DeleteMessage {
                chat_id,
                message_id,
                revoke,
            } => {
                req.delete_messages(chat_id, vec![message_id], revoke).await;
                let _ = proxy.message(GuiEvent::Status("Message deleted".into(), false));
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::PinMessage {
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
                    let _ = proxy.message(GuiEvent::Status(msg.into(), false));
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::ForwardMessage {
                from_chat_id,
                message_id,
                to_chat_id,
            } => match req
                .forward_messages(to_chat_id, from_chat_id, vec![message_id], false)
                .await
            {
                Ok(_) => {
                    let _ = proxy.message(GuiEvent::Status("Message forwarded".into(), false));
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::LoadReactions {
                chat_id,
                message_id,
            } => match req.available_reactions(chat_id, message_id).await {
                Ok(emojis) => {
                    let _ = proxy.message(GuiEvent::ReactionsLoaded {
                        chat_id,
                        message_id,
                        emojis,
                    });
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::SetReaction {
                chat_id,
                message_id,
                emoji,
            } => {
                let chosen = store
                    .get_message(message_id)
                    .is_some_and(|m| m.reactions().iter().any(|r| r.emoji == emoji && r.chosen));
                match req.set_reaction(chat_id, message_id, emoji, !chosen).await {
                    Ok(()) => {
                        let _ = proxy.message(GuiEvent::StoreUpdated {
                            sidebar: true,
                            timeline: true,
                        });
                    }
                    Err(e) => {
                        let _ = proxy.message(GuiEvent::Status(e.message, true));
                    }
                }
            }
            GuiCommand::CopyMessageLink {
                chat_id,
                message_id,
            } => match req.message_link(chat_id, message_id).await {
                Ok(link) => {
                    let _ = proxy.message(GuiEvent::Status(format!("Link: {link}"), false));
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::PickFiles => {
                let title = store
                    .name_of_open_chat_id()
                    .map_or_else(|| "Send files".to_owned(), |n| format!("Send files to {n}"));
                match file_chooser::pick_files(&title, || false).await {
                    Ok(Answer::Picked(paths)) if !paths.is_empty() => {
                        let strings = paths.iter().map(|p| p.display().to_string()).collect();
                        let _ = proxy.message(GuiEvent::FilesPicked(strings));
                    }
                    Ok(Answer::Picked(_)) => {
                        let _ = proxy.message(GuiEvent::Status(
                            "Only local files can be sent".into(),
                            true,
                        ));
                    }
                    Ok(Answer::Cancelled) => {}
                    Err(e) => {
                        let _ = proxy.message(GuiEvent::Status(e.to_string(), true));
                    }
                }
            }
            GuiCommand::PasteAttachment => {
                let res =
                    tokio::task::spawn_blocking(tgrs_app::attachment::clipboard_attachments).await;
                match res {
                    Ok(Ok(paths)) if !paths.is_empty() => {
                        let strings = paths.iter().map(|p| p.display().to_string()).collect();
                        let _ = proxy.message(GuiEvent::FilesPicked(strings));
                    }
                    Ok(Ok(_)) => {
                        let _ = proxy.message(GuiEvent::Status(
                            "No files or images on clipboard".into(),
                            false,
                        ));
                    }
                    Ok(Err(e)) => {
                        let _ = proxy.message(GuiEvent::Status(e, true));
                    }
                    Err(e) => {
                        let _ = proxy.message(GuiEvent::Status(e.to_string(), true));
                    }
                }
            }
            GuiCommand::SendFiles { paths, send_as } => {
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
                    let _ = proxy.message(GuiEvent::Status(p, true));
                }
                let topic = store.open_send_topic();
                for group in tgrs_tdlib::client::send_groups(&paths, send_as) {
                    let res = if group.len() > 1 {
                        req.send_album(group, String::new(), chat_id, topic.clone(), None, send_as)
                            .await
                            .map(|_| ())
                    } else if let Some(one) = group.into_iter().next() {
                        req.send_file(one, String::new(), chat_id, topic.clone(), None, send_as)
                            .await
                            .map(|_| ())
                    } else {
                        Ok(())
                    };
                    if let Err(e) = res {
                        let _ = proxy.message(GuiEvent::Status(
                            format!("Upload failed: {}", e.message),
                            true,
                        ));
                    }
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::OpenMedia(message_id) => {
                let Some(entry) = store.get_message(message_id) else {
                    return;
                };
                let Some(m) = entry.media().cloned() else {
                    return;
                };
                let path = if let Some(p) = m.file.downloaded_path() {
                    p.to_owned()
                } else {
                    store.start_transfer(&m, TransferPurpose::Open);
                    let _ = proxy.message(GuiEvent::StoreUpdated {
                        sidebar: true,
                        timeline: true,
                    });
                    match req.files().download(m.file.id).await {
                        Ok(p) => {
                            store.set_transfer_state(m.file.id, TransferState::Done);
                            p
                        }
                        Err(e) => {
                            store.set_transfer_state(
                                m.file.id,
                                TransferState::Failed(e.message.clone()),
                            );
                            let _ = proxy.message(GuiEvent::Status(e.message, true));
                            return;
                        }
                    }
                };
                if let Err(e) = media::open_with_default_app(Path::new(&path)).await {
                    let _ = proxy.message(GuiEvent::Status(e.to_string(), true));
                }
            }
            GuiCommand::SaveMedia(message_id) => {
                let Some(entry) = store.get_message(message_id) else {
                    return;
                };
                let Some(m) = entry.media().cloned() else {
                    return;
                };
                let suggested = m.suggested_file_name();
                let path = if let Some(p) = m.file.downloaded_path() {
                    p.to_owned()
                } else {
                    store.start_transfer(&m, TransferPurpose::Save);
                    let _ = proxy.message(GuiEvent::StoreUpdated {
                        sidebar: true,
                        timeline: true,
                    });
                    match req.files().download(m.file.id).await {
                        Ok(p) => {
                            store.set_transfer_state(m.file.id, TransferState::Done);
                            p
                        }
                        Err(e) => {
                            store.set_transfer_state(
                                m.file.id,
                                TransferState::Failed(e.message.clone()),
                            );
                            let _ = proxy.message(GuiEvent::Status(e.message, true));
                            return;
                        }
                    }
                };
                let dir = settings.app.download_dir.clone();
                let saved = tokio::task::spawn_blocking(move || {
                    media::save_to_dir(Path::new(&path), &dir, &suggested)
                })
                .await;
                match saved {
                    Ok(Ok(dest)) => {
                        let _ = proxy.message(GuiEvent::Status(
                            format!("Saved to {}", dest.display()),
                            false,
                        ));
                    }
                    Ok(Err(e)) => {
                        let _ = proxy.message(GuiEvent::Status(e.to_string(), true));
                    }
                    Err(e) => {
                        let _ = proxy.message(GuiEvent::Status(e.to_string(), true));
                    }
                }
            }
            GuiCommand::OpenUrl(target) => {
                let Some(url) = media::link_url(&target) else {
                    let _ = proxy.message(GuiEvent::Status(
                        format!("Refused non-web link: {target}"),
                        true,
                    ));
                    return;
                };
                if let Err(e) = media::open_url(&url).await {
                    let _ = proxy.message(GuiEvent::Status(e.to_string(), true));
                }
            }
            GuiCommand::DecodePreview { file_id, path } => {
                #[cfg(feature = "media-preview")]
                {
                    let local = if !path.is_empty() && Path::new(&path).is_file() {
                        path
                    } else {
                        match req.files().download(file_id).await {
                            Ok(p) => p,
                            Err(_) => return,
                        }
                    };
                    let decoded = tokio::task::spawn_blocking(move || decode_image_frames(&local))
                        .await
                        .ok()
                        .flatten();
                    if let Some(frames) = decoded {
                        let _ = proxy.message(GuiEvent::PreviewDecoded { file_id, frames });
                    }
                }
                #[cfg(not(feature = "media-preview"))]
                let _ = (file_id, path);
            }
            GuiCommand::DecodeMinithumbnail {
                message_id,
                base64_jpeg,
            } => {
                #[cfg(feature = "media-preview")]
                {
                    let decoded =
                        tokio::task::spawn_blocking(move || decode_minithumbnail(&base64_jpeg))
                            .await
                            .ok()
                            .flatten();
                    if let Some(brush) = decoded {
                        let _ = proxy.message(GuiEvent::MinithumbnailDecoded { message_id, brush });
                    }
                }
                #[cfg(not(feature = "media-preview"))]
                let _ = (message_id, base64_jpeg);
            }
            GuiCommand::SearchMessages(query) => {
                let chat_id = store.open_chat_id_i64();
                if chat_id == 0 {
                    return;
                }
                let topic = store.open_message_topic();
                match req.search_chat_messages(chat_id, topic, query, 50).await {
                    Ok(results) => {
                        let _ = proxy.message(GuiEvent::SearchResults(results));
                    }
                    Err(e) => {
                        let _ = proxy.message(GuiEvent::Status(e.message, true));
                    }
                }
            }
            GuiCommand::LoadPinnedMessages(chat_id) => {
                let topic = store.open_message_topic();
                let pinned = req.fetch_all_pinned_messages(chat_id, topic).await;
                store.set_open_chat_pinned(pinned.clone());
                let _ = proxy.message(GuiEvent::PinnedLoaded(pinned));
            }
            GuiCommand::LoadTopics(chat_id) => {
                if let Ok(topics) = req.get_forum_topics(chat_id).await {
                    store.set_open_chat_topics(topics);
                    let _ = proxy.message(GuiEvent::StoreUpdated {
                        sidebar: true,
                        timeline: true,
                    });
                }
            }
            GuiCommand::LoadStickerSets => match req.get_sticker_sets().await {
                Ok(sets) => {
                    let _ = proxy.message(GuiEvent::StickerSetsLoaded(sets));
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::LoadStickerSet(set_id) => match req.get_sticker_set(set_id).await {
                Ok(set) => {
                    let _ = proxy.message(GuiEvent::StickerSetLoaded(set));
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::SendSticker { chat_id, sticker } => {
                let topic = store.open_send_topic();
                if let Err(e) = req.send_sticker(&sticker, chat_id, topic, None).await {
                    let _ = proxy.message(GuiEvent::Status(
                        format!("Sticker send failed: {}", e.message),
                        true,
                    ));
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::SetChatMuted(chat_id, muted) => {
                if let Err(e) = req.set_chat_muted(chat_id, muted).await {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::SetChatPinned(chat_id, pinned) => {
                if let Err(e) = req.set_chat_pinned(chat_id, pinned).await {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::SetChatArchived(chat_id, archived) => {
                if let Err(e) = req.set_chat_archived(chat_id, archived).await {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::SetChatRead(chat_id, read) => {
                let last_msg = store.chat_state(chat_id).map_or(0, |c| c.last_message_id);
                if let Err(e) = req.set_chat_read(chat_id, read, last_msg).await {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::ClearChatHistory(chat_id) => {
                if let Err(e) = req.clear_chat_history(chat_id, false).await {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::LeaveChat(chat_id) => {
                if let Err(e) = req.leave_chat(chat_id).await {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::DeleteChat(chat_id) => {
                if let Err(e) = req.delete_chat(chat_id).await {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::SetChatBlocked(chat_id, blocked) => {
                if let Err(e) = req.set_chat_blocked(chat_id, blocked).await {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::FindPublicChat(username) => match req.search_public_chat(&username).await {
                Ok(chat_id) => {
                    store.set_open_chat_id_i64(chat_id);
                    store.clear_open_chat_messages();
                    req.get_chat_history(chat_id).await;
                    let _ = proxy.message(GuiEvent::StoreUpdated {
                        sidebar: true,
                        timeline: true,
                    });
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::LoadProfile(chat_id) => {
                let _ = req.load_profile(chat_id).await;
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::ChangeProfile(change) => match req.change_profile(&change).await {
                Ok(()) => {
                    let _ = proxy.message(GuiEvent::Status("Profile updated".into(), false));
                    let _ = proxy.message(GuiEvent::StoreUpdated {
                        sidebar: true,
                        timeline: true,
                    });
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::LoadSessions => match req.active_sessions().await {
                Ok(sessions) => {
                    let _ = proxy.message(GuiEvent::SessionsLoaded(sessions));
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::ConfirmSession(id) => {
                let _ = req.confirm_session(id).await;
                if let Ok(sessions) = req.active_sessions().await {
                    let _ = proxy.message(GuiEvent::SessionsLoaded(sessions));
                }
            }
            GuiCommand::TerminateSession(id) => {
                let _ = req.terminate_session(id).await;
                if let Ok(sessions) = req.active_sessions().await {
                    let _ = proxy.message(GuiEvent::SessionsLoaded(sessions));
                }
            }
            GuiCommand::TerminateOtherSessions => {
                let _ = req.terminate_other_sessions().await;
                if let Ok(sessions) = req.active_sessions().await {
                    let _ = proxy.message(GuiEvent::SessionsLoaded(sessions));
                }
            }
            GuiCommand::LoadStorage => match req.storage_usage().await {
                Ok(usage) => {
                    let _ = proxy.message(GuiEvent::StorageLoaded(usage));
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::ClearCache(chat_id) => {
                match req.clear_cache(chat_id).await {
                    Ok(freed) => {
                        let _ = proxy.message(GuiEvent::Status(
                            format!("Freed {}", tgrs_core::model::format_size(freed)),
                            false,
                        ));
                    }
                    Err(e) => {
                        let _ = proxy.message(GuiEvent::Status(e.message, true));
                    }
                }
                if let Ok(usage) = req.storage_usage().await {
                    let _ = proxy.message(GuiEvent::StorageLoaded(usage));
                }
            }
            GuiCommand::PauseDownload(id) => {
                let _ = req.files().pause(id).await;
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::CancelDownload(id) => {
                let _ = req.files().cancel(id).await;
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::ClearFinishedDownloads => {
                store.clear_finished_transfers();
                let _ = proxy.message(GuiEvent::StoreUpdated {
                    sidebar: true,
                    timeline: true,
                });
            }
            GuiCommand::LoadBlocked => match req.blocked_senders().await {
                Ok(blocked) => {
                    let _ = proxy.message(GuiEvent::BlockedLoaded(blocked));
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::UnblockSender(sender) => {
                let _ = req.set_sender_blocked(sender.sender, false).await;
                if let Ok(blocked) = req.blocked_senders().await {
                    let _ = proxy.message(GuiEvent::BlockedLoaded(blocked));
                }
            }
            GuiCommand::LoadPrivacy => match req.privacy_settings().await {
                Ok(p) => {
                    let _ = proxy.message(GuiEvent::PrivacyLoaded(p));
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::SetShowReadDate(show) => {
                let _ = req.set_show_read_date(show).await;
                if let Ok(p) = req.privacy_settings().await {
                    let _ = proxy.message(GuiEvent::PrivacyLoaded(p));
                }
            }
            GuiCommand::SetPrivacyRules(setting, rules) => {
                let _ = req.set_privacy_rules(setting, &rules).await;
                if let Ok(p) = req.privacy_settings().await {
                    let _ = proxy.message(GuiEvent::PrivacyLoaded(p));
                }
            }
            GuiCommand::LoadNotificationSettings(chat_id) => {
                match req.notification_settings(chat_id).await {
                    Ok(n) => {
                        let _ = proxy.message(GuiEvent::NotificationSettingsLoaded(n));
                    }
                    Err(e) => {
                        let _ = proxy.message(GuiEvent::Status(e.message, true));
                    }
                }
            }
            GuiCommand::SetNotificationOption(target, opt, value) => {
                let _ = req.set_notification_option(target, opt, Some(value)).await;
                let open = (store.open_chat_id_i64() != 0).then(|| store.open_chat_id_i64());
                if let Ok(n) = req.notification_settings(open).await {
                    let _ = proxy.message(GuiEvent::NotificationSettingsLoaded(n));
                }
            }
            GuiCommand::ReportChat {
                chat_id,
                message_ids,
                reason,
            } => match req.report_chat(chat_id, "", message_ids, &reason).await {
                Ok(_) => {
                    let _ = proxy.message(GuiEvent::Status("Report submitted".into(), false));
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            },
            GuiCommand::SaveDraft { chat_id, text } => {
                let topic_id = store.open_topic_id();
                let _ = req.set_draft(chat_id, topic_id, &text).await;
            }
            GuiCommand::QueryInlineBot {
                chat_id,
                bot_username,
                query,
                offset,
            } => match req
                .query_inline_bot(chat_id, &bot_username, &query, &offset)
                .await
            {
                Ok(resp) => {
                    let _ = proxy.message(GuiEvent::InlineResultsLoaded(resp));
                }
                Err(e) => {
                    let _ = proxy.message(GuiEvent::InlineQueryFailed {
                        bot_username,
                        query,
                        message: e.message,
                    });
                }
            },
            GuiCommand::SendInlineResult {
                chat_id,
                query_id,
                result_id,
                reply_to,
                silent,
            } => {
                store.set_send_silently(silent);
                let topic = store.open_topic_id().map(|id| {
                    tgrs_tdlib::tdlib_rs::enums::MessageTopic::Forum(
                        tgrs_tdlib::tdlib_rs::types::MessageTopicForum { forum_topic_id: id },
                    )
                });
                let reply = reply_to.map(|mid| TdMessageReplyToMessage {
                    chat_id,
                    message_id: mid,
                });
                if let Err(e) = req
                    .send_inline_query_result(chat_id, topic, reply, query_id, result_id)
                    .await
                {
                    let _ = proxy.message(GuiEvent::Status(e.message, true));
                }
            }
        }
    });
}

#[cfg(feature = "media-preview")]
fn rgba_to_brush(rgba: image::RgbaImage) -> ImageBrush {
    let (width, height) = rgba.dimensions();
    let data = ImageData {
        data: Blob::from(rgba.into_raw()),
        format: ImageFormat::Rgba8,
        alpha_type: xilem::peniko::ImageAlphaType::Alpha,
        width,
        height,
    };
    ImageBrush::new(data)
}

#[cfg(feature = "media-preview")]
fn decode_image_frames(path: &str) -> Option<Vec<ImageBrush>> {
    use image::AnimationDecoder as _;
    use std::fs::File;
    use std::io::BufReader;

    let ext = Path::new(path)
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    // Decode multi-frame animated GIFs and animated WebP stickers (capped at 48 frames / 280px).
    if ext == "gif"
        && let Ok(file) = File::open(path)
        && let Ok(decoder) = image::codecs::gif::GifDecoder::new(BufReader::new(file))
    {
        let mut frames = Vec::new();
        for frame in decoder.into_frames().take(48).flatten() {
            let dyn_img = image::DynamicImage::ImageRgba8(frame.into_buffer());
            frames.push(rgba_to_brush(dyn_img.thumbnail(280, 280).to_rgba8()));
        }
        if !frames.is_empty() {
            return Some(frames);
        }
    }
    if ext == "webp"
        && let Ok(file) = File::open(path)
        && let Ok(decoder) = image::codecs::webp::WebPDecoder::new(BufReader::new(file))
        && decoder.has_animation()
    {
        let mut frames = Vec::new();
        for frame in decoder.into_frames().take(48).flatten() {
            let dyn_img = image::DynamicImage::ImageRgba8(frame.into_buffer());
            frames.push(rgba_to_brush(dyn_img.thumbnail(220, 220).to_rgba8()));
        }
        if !frames.is_empty() {
            return Some(frames);
        }
    }

    let img = image::open(path).ok()?;
    let resized = img.thumbnail(380, 380);
    Some(vec![rgba_to_brush(resized.to_rgba8())])
}

#[cfg(feature = "media-preview")]
fn decode_minithumbnail(b64: &str) -> Option<ImageBrush> {
    let bytes = decode_base64(b64)?;
    let img = image::load_from_memory(&bytes).ok()?;
    Some(rgba_to_brush(img.to_rgba8()))
}

#[cfg(feature = "media-preview")]
fn decode_base64(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let mut buf: u32 = 0;
    let mut bits: u8 = 0;
    for b in input.bytes() {
        let val = match b {
            b'A'..=b'Z' => b - b'A',
            b'a'..=b'z' => b - b'a' + 26,
            b'0'..=b'9' => b - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' | b'\n' | b'\r' | b' ' | b'\t' => continue,
            _ => return None,
        };
        buf = (buf << 6) | u32::from(val);
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((buf >> bits) as u8);
        }
    }
    Some(out)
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
    proxy: &MessageProxy<GuiEvent>,
) {
    #[cfg(feature = "keychain")]
    {
        let Ok(key) = tgrs_app::credentials::generate_database_key() else {
            return;
        };
        if let Err(e) = keychain.save_database_key(database_dir, &key) {
            if store == CredentialStore::Keychain {
                let _ = proxy.message(GuiEvent::Status(e.to_string(), true));
            }
            return;
        }
        if let Err(e) = client.set_database_encryption_key(key).await {
            let _ = keychain.delete_database_key(database_dir);
            let _ = proxy.message(GuiEvent::Status(
                format!("failed to encrypt TDLib DB: {}", e.message),
                true,
            ));
        }
    }
    #[cfg(not(feature = "keychain"))]
    let _ = (client, keychain, store, database_dir, proxy);
}

fn forget_db_key(store: CredentialStore, database_dir: &Path) {
    if store == CredentialStore::Plain {
        return;
    }
    if let Ok(chain) = Keychain::system() {
        let _ = chain.delete_database_key(database_dir);
    }
}
