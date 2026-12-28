//! `tgrs-xilem`: Xilem-based graphical Telegram client sharing `tgrs-core`, `tgrs-tdlib`, and `tgrs-app`.

use tgrs_assets::fonts::Fonts;
use tgrs_i18n::t;
use tgrs_xilem_ui::tokens::font::{font_context, install_fonts};

mod bridge;
mod cli;
mod run;
mod screens;
mod state;
mod theme;

use std::{process::ExitCode, sync::Arc};

use clap::Parser;
use tgrs_app::{
    bridge::{RunningBackend, run_logout, spawn_backend},
    settings::SharedSettings,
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
            eprintln!("tgrs-gui: {e}");
            return ExitCode::FAILURE;
        }
    };

    let _log_guard = match tgrs_app::logger::init(&settings.logging, cli.command.is_some()) {
        Ok(guard) => Some(guard),
        Err(e) => {
            eprintln!("tgrs-gui: warning: failed to start logger: {e}");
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
                eprintln!("tgrs-gui: {e}");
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

    let mut fonts = Fonts::load(&settings.theme.fonts.family, &settings.theme.fonts.fallback);
    install_fonts(fonts.families(), fonts.code().unwrap_or_default());
    let (shortcuts, pressed) = tokio::sync::mpsc::unbounded_channel();
    let state = AppState::new(settings, store, commands, events, pressed);
    let theme = state.theme;
    let app = Xilem::new(state, move |state: &mut AppState| {
        let title = state.session.window_title();
        std::iter::once(
            window(state.window, title, app_logic(state)).with_options(|options| {
                options
                    .with_initial_inner_size(size)
                    .on_close(|state: &mut AppState| state.running = false)
            }),
        )
    })
    .with_default_base_color(theme.palette.bg);

    let ran = run::run(
        app,
        tgrs_xilem_ui::tokens::default_properties(theme),
        font_context(fonts.files()),
        shortcuts,
    );
    thread.stop();
    if let Err(e) = ran {
        eprintln!("tgrs-gui: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
