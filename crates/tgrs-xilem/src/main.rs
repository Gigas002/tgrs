//! `tgrs-xilem`: Xilem-based graphical Telegram client sharing `tgrs-core`, `tgrs-tdlib`, and `tgrs-app`.

use tgrs_i18n::t;
use tgrs_xilem_ui::tokens::default_properties;

mod bridge;
mod cli;
mod emoji;
mod run;
mod screens;
mod state;
#[cfg(test)]
mod test_support;
mod theme;

use std::{process::ExitCode, sync::Arc};

use clap::Parser;
use tgrs_app::{
    bridge::{RunningBackend, run_logout, spawn_backend},
    session::SystemClock,
    settings::SharedSettings,
    theme::watch::Watch,
};
use tgrs_client::store::Store;
use xilem::{Xilem, dpi::LogicalSize, window};

use crate::{
    cli::{Cli, Command},
    screens::app_logic,
    state::AppState,
};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let settings = match SharedSettings::resolve(cli.overrides(), &|k| std::env::var_os(k)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("tgrs-xilem: {e}");
            return ExitCode::from(2);
        }
    };

    let _log_guard = match tgrs_app::logger::init(&settings.logging, cli.command.is_some()) {
        Ok(guard) => Some(guard),
        Err(e) => {
            eprintln!("tgrs-xilem: warning: failed to start logger: {e}");
            None
        }
    };

    settings.log_warnings();

    if cli.command == Some(Command::Logout) {
        return match run_logout(&settings) {
            Ok(()) => {
                println!("{}", t!("cli-logged-out"));
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("tgrs-xilem: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let size = LogicalSize::new(settings.gui.window_width, settings.gui.window_height);
    let store = Arc::new(Store::default());
    let RunningBackend {
        commands,
        events,
        thread,
    } = spawn_backend(settings.clone(), Arc::clone(&store), cli.demo);

    let (sender, themes) = tokio::sync::mpsc::unbounded_channel();
    let watch = Watch::new(settings.theme_file.clone(), settings.dirs.home.clone());
    if let Err(e) = watch.start(move |change| sender.send(change).is_ok()) {
        eprintln!("tgrs-xilem: warning: can't watch the theme: {e}");
    }

    let (shortcuts, pressed) = tokio::sync::mpsc::unbounded_channel();
    let (fonts, for_text) = std::sync::mpsc::channel();
    let backend = (commands, events);
    let clock = Arc::new(SystemClock);
    let state = AppState::new(settings, store, backend, pressed, themes, fonts, clock);
    let window_id = state.window;
    let keys = Arc::clone(&state.keys);
    let seen = Arc::clone(&state.seen);
    // Those of the window count from the first change on
    let properties = default_properties(state.theme);
    let app = Xilem::new(state, move |state: &mut AppState| {
        let title = state.session.window_title();
        let framed_here = state.settings.theme.window.is_framed_here();
        std::iter::once(
            window(state.window, title, app_logic(state))
                .with_base_color(state.theme.palette.bg)
                .with_default_properties(Arc::clone(&state.properties))
                .with_options(|options| {
                    options
                        .with_initial_inner_size(size)
                        .with_decorations(!framed_here)
                        .with_transparent(state.rounds)
                        .on_close(|state: &mut AppState| state.running = false)
                }),
        )
    });

    let ran = run::run(
        app,
        window_id,
        properties,
        for_text,
        (keys, seen),
        shortcuts,
    );
    thread.stop();
    if let Err(e) = ran {
        eprintln!("tgrs-xilem: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
