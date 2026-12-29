//! The `tgrs` binary: parses the command line, resolves the settings and runs the app.
//! The modules are in the crate's library (`lib.rs`).

use std::process::ExitCode;

use clap::Parser;
use tgrs_ratatui::{app, cli::Cli, logger, settings::Settings, ui::terminal::TuiBackend};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let settings = match Settings::resolve(cli.into(), |key| std::env::var_os(key)) {
        Ok(settings) => settings,
        Err(err) => {
            eprintln!("tgrs: {err}");
            return ExitCode::from(2);
        }
    };

    let _guard = match logger::init(&settings) {
        Ok(guard) => guard,
        Err(err) => {
            eprintln!("tgrs: failed to initialize logging: {err}");
            return ExitCode::FAILURE;
        }
    };

    for warning in &settings.warnings {
        tracing::warn!("{warning}");
        eprintln!("tgrs: {warning}");
    }

    // Restore the terminal before the panic message is printed.
    let (mouse, paste) = (settings.app.mouse_support, settings.app.paste_support);
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let _ = TuiBackend::force_exit(mouse, paste);
        tracing::error!("{info}");
        default_hook(info);
    }));

    match app::run(&settings) {
        Ok(()) => ExitCode::SUCCESS,
        Err(app::error::AppError::Interrupted) => ExitCode::from(130),
        Err(err) => {
            tracing::error!("{err}");
            eprintln!("tgrs: {err}");
            ExitCode::FAILURE
        }
    }
}
