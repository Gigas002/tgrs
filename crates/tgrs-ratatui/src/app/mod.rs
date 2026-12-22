//! Application orchestration: runs the chosen command and the TUI event loop.

/// What the keys and the client ask the app and the UI to do.
pub mod action;
pub mod auth;
mod backend;
/// The state shared between the run loop and the UI.
pub mod context;
/// Why the app stopped.
pub mod error;
/// Terminal input.
pub mod event;
#[cfg(feature = "media-preview")]
pub mod media;

#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    io,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use crossterm::event::KeyCode;
use ratatui::layout::Rect;
use tgrs_app::bridge::{Backend, BackendCommand, BackendConfig, ConnectError, Connection};
use tgrs_core::model::TdChatList;
use tgrs_tdlib::{
    client::{Client, Notification},
    convert::chat_list_to_td,
    store::Store,
};

use crate::{
    app::{
        action::Action, auth::StdinAuthenticator, context::AppContext, error::AppError,
        event::Event,
    },
    config::FileChooser,
    editor, notifier,
    screens::leader_menu::LeaderMenu,
    settings::{ActionBinding, Command, Settings, is_plain_char},
    ui::component_name::ComponentName,
    ui::{
        Tui,
        events::Events,
        terminal::{self, TuiBackend},
    },
};

/// Chats fetched at startup so the list reaches its latest state quickly.
const INITIAL_CHATS: i32 = 200;
/// How often the screen is redrawn with nothing else happening, for what
/// expires with time (status messages, typing notices).
const CLOCK_TICK: Duration = Duration::from_secs(1);

/// Runs the command selected on the command line.
pub fn run(settings: &Settings) -> Result<(), AppError> {
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(run_telegram(settings))
}

/// Logs in, then runs the command that needs Telegram.
async fn run_telegram(settings: &Settings) -> Result<(), AppError> {
    let store = Arc::new(Store::default());
    let mut auth = StdinAuthenticator::default();
    let mut connection = Connection::open(
        settings.telegram.clone(),
        &settings.tdlib_log,
        settings.credentials,
        Arc::clone(&store),
    )
    .await
    .map_err(ConnectError::from)?;
    if matches!(settings.command, Command::Logout) {
        return Ok(connection.log_out(&mut auth).await?);
    }

    let config = BackendConfig {
        notifications: settings.notifications.clone(),
        media: settings.media,
        privacy: settings.privacy,
        download_dir: settings.app.download_dir.clone(),
    };
    let result = match connection.sign_in(&mut auth, &config).await {
        Ok(()) => {
            let app_context = Arc::new(AppContext::new(settings, store));
            run_tui(app_context, &mut connection, config).await
        }
        Err(e) => Err(e.into()),
    };
    connection.close(&mut auth).await;
    result
}

/// The TUI event loop.
// The action receiver's lock is held while waiting: the loop is its only
// reader, and it's let go before the actions are handled.
#[allow(clippy::await_holding_lock)]
async fn run_tui(
    app_context: Arc<AppContext>,
    connection: &mut Connection,
    config: BackendConfig,
) -> Result<(), AppError> {
    tracing::info!("starting the TUI");
    let mut tui = Tui::new(Arc::clone(&app_context));
    let mut tui_backend = TuiBackend::new(Arc::clone(&app_context))?;

    connection.client.disable_animated_emoji(true).await;
    let (events, mut events_rx) = tokio::sync::mpsc::unbounded_channel();
    let backend = Backend::new(
        connection.client.requests(),
        Arc::clone(app_context.store()),
        config,
        events,
    );

    tui_backend.enter()?;
    if app_context.notifications().unread_in_title {
        terminal::save_window_title();
        terminal::set_window_title(&notifier::window_title(0));
    }
    tui.register_action_handler(app_context.action_tx().clone())?;
    app_context.mark_dirty();

    // The chat list only rebuilds on LoadChats/ChatHistoryAppended/Resize.
    app_context
        .action_tx()
        .send(Action::LoadChats(TdChatList::Main, INITIAL_CHATS))?;
    if app_context.media().trims_cache() {
        app_context.action_tx().send(Action::TrimCache)?;
    }

    // Only for what changes with time alone: status messages and typing
    // notices expiring. Everything else redraws when it changes.
    let mut clock = tokio::time::interval(CLOCK_TICK);
    clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    // Sleep until something happens, handle everything queued, then draw
    // once if anything changed.
    let result = loop {
        let mut event = None;
        let mut notification = None;
        let mut answer = None;
        let mut action = None;
        {
            let mut action_rx = app_context.action_rx();
            tokio::select! {
                e = Events::next(&mut tui_backend) => event = e,
                n = connection.notifications.recv() => notification = n,
                a = events_rx.recv() => answer = a,
                a = action_rx.recv() => action = a,
                _ = clock.tick() => app_context.mark_dirty(),
            }
        }
        let step = async {
            let mut event = event;
            while let Some(ev) = event.take().or_else(|| Events::try_next(&mut tui_backend)) {
                handle_tui_backend_one_event(
                    Arc::clone(&app_context),
                    &mut tui,
                    &mut tui_backend,
                    ev,
                )
                .await?;
            }
            for n in notification.into_iter().chain(std::iter::from_fn(|| {
                connection.notifications.try_recv().ok()
            })) {
                handle_notification(&app_context, &backend, n);
            }
            for event in answer
                .into_iter()
                .chain(std::iter::from_fn(|| events_rx.try_recv().ok()))
            {
                backend::handle_event(&app_context, event);
            }
            handle_app_actions(
                Arc::clone(&app_context),
                &mut tui,
                &mut tui_backend,
                &mut connection.client,
                &backend,
                action,
            )
            .await
        };
        if let Err(err) = step.await {
            break Err(err);
        }
        if app_context.should_render() {
            if let Err(err) = tui_backend.terminal.draw(|f| {
                tui.draw(f, f.area()).unwrap();
            }) {
                break Err(err.into());
            }
            app_context.clear_render_flag();
        }
        if app_context.quit_acquire() || !connection.client.is_authorized() {
            break Ok(());
        }
    };

    if app_context.notifications().unread_in_title {
        terminal::restore_window_title();
    }
    tui_backend.exit();
    tracing::info!("quitting");
    // Clear the terminal and move the cursor to the top left corner.
    let _ = io::Write::write_all(&mut io::stdout().lock(), b"\x1b[2J\x1b[1;1H");
    result
}

/// Hands a store change to the backend and redraws what it touched.
fn handle_notification(app_context: &AppContext, backend: &Backend, notification: Notification) {
    // The chat pane follows new messages when the reader is already at the latest one
    let added = matches!(notification, Notification::OpenChatMessageAdded(_));
    let changed = backend.notify(notification);
    if changed.sidebar || added {
        let _ = app_context.action_tx().send(Action::ChatHistoryAppended);
    } else if changed.timeline {
        app_context.mark_dirty();
    }
}

#[allow(clippy::await_holding_lock)]
/// Handle a single TUI backend event.
async fn handle_tui_backend_one_event(
    app_context: Arc<AppContext>,
    tui: &mut Tui,
    events: &mut impl Events,
    event: Event,
) -> Result<(), AppError> {
    // Input is answered on screen right away
    app_context.mark_dirty();
    match event {
        Event::Resize(width, height) => {
            app_context.mark_dirty();
            app_context
                .action_tx()
                .send(Action::Resize(width, height))?;
        }
        Event::Key(key, modifiers) => {
            let focused = app_context.focused_component();
            let keymap_config = app_context.keymap_config();
            let key_event = Event::Key(key, modifiers);

            if focused == Some(ComponentName::LeaderMenu) {
                return handle_leader_key(&app_context, &key_event);
            }
            // The chat search takes typed characters as text, and Esc ends it
            let typing = focused == Some(ComponentName::ChatList) && app_context.is_typing();
            if typing && (is_plain_char(&key_event) || key == KeyCode::Esc) {
                app_context
                    .action_tx()
                    .send(Action::Key(key, modifiers.into()))?;
                return Ok(());
            }

            // Merged map (core + component): component map includes core_window + mode-specific keys.
            let should_check_keymap =
                focused.is_none() || keymap_config.get_map_of(focused).contains_key(&key_event);

            if should_check_keymap {
                let keymap = keymap_config.get_map_of(focused);
                if let Some(action_binding) = keymap.get(&key_event) {
                    match action_binding {
                        ActionBinding::Single { action, .. } => {
                            app_context.action_tx().send(action.clone())?;
                            return Ok(());
                        }
                        ActionBinding::Multiple(map_event_action) => {
                            consume_until_single_action(
                                &app_context,
                                events,
                                map_event_action.clone(),
                            )
                            .await;
                            return Ok(());
                        }
                    }
                }
            }
            app_context
                .action_tx()
                .send(Action::from_key_event(key, modifiers))?;
        }
        Event::FocusLost => app_context.action_tx().send(Action::FocusLost)?,
        Event::FocusGained => app_context.action_tx().send(Action::FocusGained)?,
        Event::Paste(ref text) => app_context.action_tx().send(Action::Paste(text.clone()))?,
        _ => {}
    }

    if let Some(action) = tui.handle_events(Some(event.clone()))? {
        app_context.action_tx().send(action)?
    }
    Ok(())
}

#[allow(clippy::await_holding_lock)]
/// The rest of a key sequence: reads `events` until one completes a binding of
/// `map_event_action`, and sends its action. Keys that don't are dropped. It gives up at
/// the first key read once the whole seconds since it started exceed 1 (by `app_context`'s
/// clock); it doesn't stop waiting for that key on its own.
async fn consume_until_single_action(
    app_context: &AppContext,
    events: &mut impl Events,
    map_event_action: HashMap<Event, ActionBinding>,
) {
    let start = app_context.now();
    loop {
        if let Some(event) = events.next().await
            && let Some(ActionBinding::Single { action, .. }) = map_event_action.get(&event)
        {
            app_context.action_tx().send(action.clone()).unwrap();
            break;
        }
        if app_context.now().duration_since(start).as_secs() > 1 {
            break;
        }
    }
}

/// A key pressed in the leader menu: its `[leader_menu]` binding runs after
/// the menu closes (and gives the focus back); any other key just closes it.
/// The keys that move through the entries keep it open.
fn handle_leader_key(app_context: &AppContext, key: &Event) -> Result<(), AppError> {
    let action_tx = app_context.action_tx();
    let action = match app_context
        .keymap_config()
        .section(ComponentName::LeaderMenu)
        .and_then(|section| section.get(key))
    {
        Some(ActionBinding::Single { action, .. }) => Some(action.clone()),
        _ => None,
    };
    match action {
        Some(action) if LeaderMenu::navigates(&action) => action_tx.send(action)?,
        Some(Action::HideLeaderMenu) | None => action_tx.send(Action::HideLeaderMenu)?,
        Some(action) => {
            action_tx.send(Action::HideLeaderMenu)?;
            action_tx.send(action)?;
        }
    }
    Ok(())
}

/// TDLib can emit long bursts of chat-list-related updates. The main loop would otherwise drain
/// thousands of [`Action::ChatHistoryAppended`] / [`Action::Refresh`] in one turn, each forcing
/// chat list work. Compress any run consisting only of those two variants to at most one refresh
/// tick plus one list sync (order preserved relative to other actions).
fn fold_chat_list_refresh_actions(actions: Vec<Action>) -> Vec<Action> {
    if actions.is_empty() {
        return actions;
    }
    let mut out = Vec::with_capacity(actions.len());
    let mut i = 0;
    while i < actions.len() {
        if matches!(actions[i], Action::ChatHistoryAppended | Action::Refresh) {
            let mut saw_refresh = false;
            let mut saw_cha = false;
            while i < actions.len()
                && matches!(actions[i], Action::ChatHistoryAppended | Action::Refresh)
            {
                match &actions[i] {
                    Action::Refresh => saw_refresh = true,
                    Action::ChatHistoryAppended => saw_cha = true,
                    _ => {}
                }
                i += 1;
            }
            if saw_refresh {
                out.push(Action::Refresh);
            }
            if saw_cha {
                out.push(Action::ChatHistoryAppended);
            }
        } else {
            out.push(actions[i].clone());
            i += 1;
        }
    }
    out
}

/// Handle incoming actions from the application.
///
/// Bursts of [`Action::ChatHistoryAppended`] / [`Action::Refresh`] are folded before handling
/// ([`fold_chat_list_refresh_actions`]) so one TDLib flurry does not run thousands of chat-list
/// rebuilds in a single turn.
#[allow(clippy::await_holding_lock)]
///
/// # Arguments
/// * `app_context` - An Arc wrapped AppContext struct.
/// * `tui` - A mutable reference to the Tui struct.
/// * `tui_backend` - A mutable reference to the TuiBackend struct.
/// * `client` - The Telegram client.
/// * `backend` - What asks Telegram.
///
/// # Returns
/// * `Result<(), AppError>` - An Ok result or an error.
async fn handle_app_actions(
    app_context: Arc<AppContext>,
    tui: &mut Tui,
    tui_backend: &mut TuiBackend,
    client: &mut Client,
    backend: &Backend,
    first: Option<Action>,
) -> Result<(), AppError> {
    let mut batch: Vec<Action> = first.into_iter().collect();
    while let Ok(a) = app_context.action_rx().try_recv() {
        batch.push(a);
    }
    if batch.is_empty() {
        return Ok(());
    }

    let raw_len = batch.len();
    let folded = fold_chat_list_refresh_actions(batch);
    let folded_len = folded.len();
    if raw_len > 64 {
        tracing::debug!(
            target: "tgrs::actions",
            raw = raw_len,
            folded = folded_len,
            "folded action batch (TDLib/UI burst)"
        );
    }

    // Whatever the actions change is drawn: one frame for the whole batch
    app_context.mark_dirty();
    for action in folded {
        match &action {
            Action::Render => {
                // Actual draw happens at end of loop when should_render()
            }
            Action::Refresh => {
                app_context.mark_dirty();
            }
            Action::Resize(width, height) => {
                tui_backend
                    .terminal
                    .resize(Rect::new(0, 0, *width, *height))?;
                app_context.mark_dirty();
            }
            Action::FocusLost => {
                tui_backend.suspend()?;
                app_context.mark_dirty();
            }
            Action::FocusGained => {
                tui_backend.resume()?;
                app_context.mark_dirty();
            }
            Action::Quit => {
                app_context.quit_store(true);
            }
            Action::LoadChats(chat_list, limit) => {
                app_context.mark_dirty();
                client.load_chats(chat_list_to_td(*chat_list), *limit).await;
            }
            // The editor takes the terminal until it exits
            Action::OpenEditor(text) => {
                let command = app_context.app_config().editor.clone();
                let text = text.clone();
                tui_backend.release().await;
                let edited = tokio::task::spawn_blocking(move || {
                    editor::edit_text(&command, &text, &std::env::temp_dir())
                })
                .await;
                tui_backend.enter()?;
                // Everything is drawn again over what the editor left
                tui_backend.terminal.clear()?;
                let edited = match edited {
                    Ok(edited) => edited.map_err(|e| e.to_string()),
                    Err(e) => Err(format!("The editor failed: {e}")),
                };
                if let Err(e) = &edited {
                    tracing::warn!("{e}");
                }
                app_context.action_tx().send(Action::EditorClosed(edited))?;
            }
            // The desktop's file dialog instead of the built-in explorer
            Action::ShowFileUploadExplorer
                if app_context.app_config().file_chooser == FileChooser::System
                    && !app_context.file_dialog_missing.load(Ordering::Acquire) =>
            {
                backend.run(BackendCommand::PickFiles);
                continue;
            }
            #[cfg(feature = "media-preview")]
            Action::LoadPreview(request) => {
                media::load_preview(&app_context, client.files(), request.clone());
            }
            Action::ReplyMessage(message_id, message) => {
                app_context
                    .store()
                    .set_reply_message_i64(*message_id, message.to_string());
            }
            action => {
                if let Some(command) = backend::command_for(&app_context, action) {
                    let ends_reply = backend::ends_reply(&command);
                    backend.run(command);
                    if ends_reply {
                        app_context.action_tx().send(Action::HideChatWindowReply)?;
                    }
                }
            }
        }

        tui.update(action)
    }

    if raw_len >= 32 {
        tokio::task::yield_now().await;
    }
    Ok(())
}
