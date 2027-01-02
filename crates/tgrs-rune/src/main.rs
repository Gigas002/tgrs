//! `tgrs-rune`: Rune-based graphical Telegram client sharing `tgrs-core`, `tgrs-tdlib`, and
//! `tgrs-app`.

mod app;
mod cli;
mod design;
mod keys;
mod screens;

use std::{process::ExitCode, sync::Arc};

use clap::Parser;
use rune::{App, AppSpec, Titlebar, Waker};
use tgrs_app::{
    bridge::{RunningBackend, run_logout, spawn_backend},
    session::SystemClock,
    settings::SharedSettings,
};
use tgrs_client::store::Store;
use tgrs_i18n::t;

use crate::{
    app::{TelegramApp, poll, setup, view},
    cli::{Cli, Command},
    design::Families,
};

/// The window over `app`, with text in `fonts`, which `setup` makes ready.
fn window(
    app: TelegramApp,
    fonts: &'static [&'static [u8]],
    setup: Option<fn(&mut TelegramApp, Waker)>,
) -> App<TelegramApp> {
    let gui = &app.settings.gui;
    let size = (gui.window_width as f32, gui.window_height as f32);
    let theme = &app.settings.theme;
    // Rune asks the desktop for one or the other once, when it opens the window
    let own_frame = theme.window.is_framed_here().then(|| {
        let height = theme.tokens.size("windowTitle.height");
        Titlebar::new(height).own_frame(true).controls(false)
    });
    let window = AppSpec {
        setup,
        poll: Some(poll),
        fonts,
        ..AppSpec::without_init("tgrs", size, view)
    }
    .with_state(app)
    .app_id("tgrs-rune")
    .on_key_capture(keys::take);
    match own_frame {
        Some(titlebar) => window.titlebar(titlebar),
        None => window,
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let settings = match SharedSettings::resolve(cli.overrides(), &|k| std::env::var_os(k)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("tgrs-rune: {e}");
            return ExitCode::from(2);
        }
    };

    let _log_guard = match tgrs_app::logger::init(&settings.logging, cli.command.is_some()) {
        Ok(guard) => Some(guard),
        Err(e) => {
            eprintln!("tgrs-rune: warning: failed to start logger: {e}");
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
                eprintln!("tgrs-rune: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let store = Arc::new(Store::default());
    let RunningBackend {
        commands,
        events,
        thread,
    } = spawn_backend(settings.clone(), Arc::clone(&store), cli.demo);
    let families = Families::new(&settings.theme, &Families::default());
    design::install(&settings.theme, Some(&families));
    let files = families.files.clone().leak();
    let app = TelegramApp::new(
        settings,
        store,
        commands,
        events,
        Some(families),
        Arc::new(SystemClock),
    );
    // The arguments are this program's, not Rune's
    let run = window(app, files, Some(setup))
        .args(Vec::<String>::new())
        .try_run();
    thread.stop();
    match run {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tgrs-rune: {e}");
            ExitCode::FAILURE
        }
    }
}
