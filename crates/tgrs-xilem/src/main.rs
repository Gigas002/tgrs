//! `tgrs-xilem`: Xilem-based graphical Telegram client sharing `tgrs-core`, `tgrs-tdlib`, and `tgrs-app`.

mod bridge;
mod cli;
mod screens;
mod state;

use std::process::ExitCode;

use clap::Parser;
use tgrs_app::settings::SharedSettings;
use xilem::{EventLoop, WindowOptions, Xilem, dpi::LogicalSize};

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

    if cli.command == Some(Command::Logout) {
        return match tgrs_app::bridge::run_logout(&settings) {
            Ok(()) => {
                println!("Logged out of Telegram.");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("tgrs-gui: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let window_options = WindowOptions::new("tgrs").with_initial_inner_size(LogicalSize::new(
        settings.gui.window_width,
        settings.gui.window_height,
    ));

    let state = AppState::new(settings, cli.demo);
    let theme = state.theme;
    let app = Xilem::new_simple(state, app_logic, window_options)
        .with_default_properties(tgrs_xilem_ui::tokens::default_properties(theme))
        .with_default_base_color(theme.palette.bg);

    if let Err(e) = app.run_in(EventLoop::with_user_event()) {
        eprintln!("tgrs-gui: {e}");
        return ExitCode::FAILURE;
    }
    ExitCode::SUCCESS
}
