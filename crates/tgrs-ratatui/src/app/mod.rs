//! Application orchestration: runs the chosen command and the TUI event loop.

use tgrs_i18n::t;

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
pub(crate) mod test_support;
#[cfg(test)]
mod tests;

use std::{
    collections::HashMap,
    io,
    path::Path,
    sync::{Arc, atomic::Ordering},
    time::Duration,
};

use crossterm::event::KeyCode;
use ratatui::layout::Rect;
use tgrs_app::bridge::{
    BackendCommand, BackendConfig, BackendEvent, Connection, OwnFiles,
    run_demo_backend_with_sounds, serve,
};
use tgrs_app::theme::watch::Watch;
use tgrs_client::store::Store;
use tokio::sync::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::{
    app::{
        action::Action, auth::StdinAuthenticator, context::AppContext, error::AppError,
        event::Event,
    },
    config::FileChooser,
    editor,
    screens::leader_menu::LeaderMenu,
    settings::{ActionBinding, Command, Settings, is_plain_char, look::Restyled},
    ui::component_name::ComponentName,
    ui::{
        Tui,
        events::Events,
        terminal::{self, TuiBackend},
    },
};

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

/// Logs in, then runs the command that needs Telegram; the demo doesn't.
async fn run_telegram(settings: &Settings) -> Result<(), AppError> {
    let store = Arc::new(Store::default());
    let app_context = Arc::new(AppContext::new(settings, Arc::clone(&store)));
    let (commands, mut commands_rx) = tokio::sync::mpsc::unbounded_channel();
    let (events_tx, events) = tokio::sync::mpsc::unbounded_channel();
    if settings.command == Command::Demo {
        tokio::spawn(run_demo_backend_with_sounds(
            store,
            commands_rx,
            events_tx,
            settings.look.sounds.clone(),
        ));
        return run_tui(app_context, &settings.theme_file, commands, events).await;
    }

    let mut auth = StdinAuthenticator::default();
    let mut connection = Connection::open(
        settings.telegram.clone(),
        &settings.tdlib_log,
        settings.credentials,
        Arc::clone(&store),
    )
    .await?;
    if settings.command == Command::Logout {
        let result = connection.log_out(&mut auth).await;
        return if auth.was_interrupted() {
            Err(AppError::Interrupted)
        } else {
            Ok(result?)
        };
    }

    let config = BackendConfig {
        notifications: settings.notifications.clone(),
        media: settings.media,
        download_dir: settings.app.download_dir.clone(),
        config_dir: settings.config_dir.clone(),
        files: OwnFiles {
            config: settings.config_dir.join(tgrs_app::config::FILE_NAME),
            theme: settings.theme_file.clone(),
        },
        sounds: settings.look.sounds.clone(),
    };
    if let Err(e) = connection.sign_in(&mut auth, &config).await {
        connection.close(&mut auth).await;
        return if auth.was_interrupted() {
            Err(AppError::Interrupted)
        } else {
            Err(e.into())
        };
    }
    let (quit, mut quit_rx) = tokio::sync::oneshot::channel();
    let serving = tokio::spawn(async move {
        serve(
            &mut connection,
            store,
            config,
            &mut commands_rx,
            events_tx,
            &mut quit_rx,
        )
        .await;
        connection
    });
    let result = run_tui(app_context, &settings.theme_file, commands, events).await;
    let _ = quit.send(());
    match serving.await {
        Ok(connection) => connection.close(&mut auth).await,
        Err(e) => tracing::error!("the backend failed: {e}"),
    }
    result
}

/// The TUI event loop.
// The action receiver's lock is held while waiting: the loop is its only
// reader, and it's let go before the actions are handled.
#[allow(clippy::await_holding_lock)]
async fn run_tui(
    app_context: Arc<AppContext>,
    theme_file: &Path,
    commands: UnboundedSender<BackendCommand>,
    mut answers: UnboundedReceiver<BackendEvent>,
) -> Result<(), AppError> {
    tracing::info!("starting the TUI");
    let mut tui = Tui::new(Arc::clone(&app_context));
    let mut tui_backend = TuiBackend::new(Arc::clone(&app_context))?;

    tui_backend.enter()?;
    if app_context.notifications().unread_in_title {
        terminal::save_window_title();
        let title = app_context.session().window_title();
        terminal::set_window_title(&title);
    }
    tui.register_action_handler(app_context.action_tx().clone())?;
    app_context.mark_dirty();
    if let Err(error) = watch_theme(&app_context, theme_file) {
        tracing::warn!("theme.toml is only read at the start: {error}");
    }

    // Only for what changes with time alone: status messages and typing
    // notices expiring. Everything else redraws when it changes.
    let mut clock = tokio::time::interval(CLOCK_TICK);
    clock.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);

    // Sleep until something happens, handle everything queued, then draw
    // once if anything changed.
    let result = loop {
        let mut event = None;
        let mut answer = None;
        let mut signed_out = false;
        let mut action = None;
        {
            let mut action_rx = app_context.action_rx();
            tokio::select! {
                e = Events::next(&mut tui_backend) => event = e,
                a = answers.recv() => {
                    signed_out = a.is_none();
                    answer = a;
                }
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
            let events = answer
                .into_iter()
                .chain(std::iter::from_fn(|| answers.try_recv().ok()));
            for event in backend::fold_updates(events) {
                backend::handle_event(&app_context, event);
            }
            backend::apply_effects(&app_context, &commands, &mut |action| tui.update(action))?;
            handle_app_actions(
                Arc::clone(&app_context),
                &mut tui,
                &mut tui_backend,
                &commands,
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
        if app_context.quit_acquire() || signed_out {
            break Ok(());
        }
    };

    if app_context.notifications().unread_in_title {
        terminal::restore_window_title();
    }
    tui_backend.exit();
    tracing::info!("quitting");
    result
}

/// Sends the look of the theme's file whenever it is saved.
fn watch_theme(app_context: &AppContext, file: &Path) -> io::Result<()> {
    let watch = Watch::new(file.to_owned(), app_context.dirs().home.clone());
    let action_tx = app_context.action_tx().clone();
    let file = file.to_owned();
    watch.start(move |change| {
        let restyled = Restyled::new(change, &file);
        action_tx.send(Action::Restyle(Box::new(restyled))).is_ok()
    })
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
            // When `[app] send_with_ctrl_enter` is enabled, swap Enter and Ctrl+Enter in the prompt.
            if focused == Some(ComponentName::Prompt)
                && key == KeyCode::Enter
                && app_context.session().send_with_ctrl_enter()
            {
                if modifiers.contains(crossterm::event::KeyModifiers::CONTROL) {
                    app_context.action_tx().send(Action::PromptSendMessage)?;
                    return Ok(());
                }
                if modifiers.is_empty() {
                    app_context
                        .action_tx()
                        .send(Action::Key(key, modifiers.into()))?;
                    return Ok(());
                }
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
        let Some(event) = events.next().await else {
            break;
        };
        if let Some(ActionBinding::Single { action, .. }) = map_event_action.get(&event) {
            let _ = app_context.action_tx().send(action.clone());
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

/// Gives `action` to the screen, and does what it changes in the session. What only the
/// terminal does is left to the caller.
fn perform(
    app_context: &Arc<AppContext>,
    tui: &mut Tui,
    commands: &UnboundedSender<BackendCommand>,
    action: Action,
) -> Result<(), AppError> {
    match &action {
        Action::Quit => app_context.quit_store(true),
        // The desktop's file dialog instead of the built-in explorer
        Action::ShowFileUploadExplorer
            if app_context.app_config().file_chooser == FileChooser::System
                && !app_context.file_dialog_missing.load(Ordering::Acquire) =>
        {
            commands.send(BackendCommand::PickFiles)?;
            return Ok(());
        }
        #[cfg(feature = "media-preview")]
        Action::LoadPreview(request) => {
            if let Some(download) = media::load_preview(app_context, request.clone()) {
                commands.send(download)?;
            }
        }
        Action::Session(action) => app_context.act(action.clone()),
        Action::Restyle(restyled) => app_context.restyle(restyled),
        _ => {}
    }
    tui.update(action);
    backend::apply_effects(app_context, commands, &mut |action| tui.update(action))?;
    Ok(())
}

/// Handles the actions waiting, the first being `first`: each goes to the screen, and what
/// it changes in the session is done before the next one.
#[allow(clippy::await_holding_lock)]
async fn handle_app_actions(
    app_context: Arc<AppContext>,
    tui: &mut Tui,
    tui_backend: &mut TuiBackend,
    commands: &UnboundedSender<BackendCommand>,
    first: Option<Action>,
) -> Result<(), AppError> {
    let mut batch: Vec<Action> = first.into_iter().collect();
    while let Ok(a) = app_context.action_rx().try_recv() {
        batch.push(a);
    }
    if batch.is_empty() {
        return Ok(());
    }
    let handled = batch.len();

    // Whatever the actions change is drawn: one frame for the whole batch
    app_context.mark_dirty();
    for action in batch {
        match &action {
            Action::Resize(width, height) => {
                tui_backend
                    .terminal
                    .resize(Rect::new(0, 0, *width, *height))?;
            }
            // Windows reports the focus unasked, and has no job control to stop with
            #[cfg(unix)]
            Action::FocusLost => tui_backend.suspend()?,
            #[cfg(unix)]
            Action::FocusGained => tui_backend.resume()?,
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
                    Err(e) => Err(t!("tui-editor-failed", error = e.to_string())),
                };
                if let Err(e) = &edited {
                    tracing::warn!("{e}");
                }
                app_context.action_tx().send(Action::EditorClosed(edited))?;
            }
            _ => {}
        }
        perform(&app_context, tui, commands, action)?;
    }

    if handled >= 32 {
        tokio::task::yield_now().await;
    }
    Ok(())
}
