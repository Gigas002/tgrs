//! `tgrs-rune`: Rune-based graphical Telegram client sharing `tgrs-core`, `tgrs-tdlib`, and
//! `tgrs-app`.

mod app;
mod cli;
mod keys;
mod screens;

use std::{process::ExitCode, sync::Arc};

use clap::Parser;
use rune::{App, AppSpec, Waker};
use tgrs_app::{
    assets::{Icon, Tokens},
    bridge::{RunningBackend, run_logout, spawn_backend},
    fonts::Fonts,
    settings::{Gui, SharedSettings},
};
use tgrs_core::t;
use tgrs_rune_ui::{
    icons::install_icons,
    tokens::{NightPalette, Size},
};
use tgrs_tdlib::store::Store;

use crate::{
    app::{Families, TelegramApp, poll, setup, view},
    cli::{Cli, Command},
};

/// Fills the design system in with the shared tokens and icons.
fn install_design(gui: &Gui) {
    let tokens = Tokens::new(gui);
    NightPalette::install(|name| tokens.color(name));
    Size::install(|name| tokens.size(name));
    install_icons(Icon::ALL.iter().map(|icon| (icon.path(), icon.svg())));
}

/// The window over `app`, which `setup` makes ready.
fn window(app: TelegramApp, setup: Option<fn(&mut TelegramApp, Waker)>) -> App<TelegramApp> {
    let gui = &app.settings.gui;
    let size = (gui.window_width as f32, gui.window_height as f32);
    AppSpec {
        setup,
        poll: Some(poll),
        ..AppSpec::without_init("tgrs", size, view)
    }
    .with_state(app)
    .app_id("tgrs-rune")
    .on_key_capture(keys::take)
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let settings = match SharedSettings::resolve(cli.overrides(), &|k| std::env::var_os(k)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("tgrs-rune: {e}");
            return ExitCode::FAILURE;
        }
    };

    let _log_guard = match tgrs_app::logger::init(&settings.logging, cli.command.is_some()) {
        Ok(guard) => Some(guard),
        Err(e) => {
            eprintln!("tgrs-rune: warning: failed to start logger: {e}");
            None
        }
    };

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

    install_design(&settings.gui);
    let store = Arc::new(Store::default());
    let RunningBackend {
        commands,
        events,
        thread,
    } = spawn_backend(settings.clone(), Arc::clone(&store), cli.demo);
    let mut system = Fonts::system();
    let families = Families {
        text: system.family(&settings.gui.font_family),
        code: system.family("monospace"),
        emoji: system.family("emoji"),
    };
    let app = TelegramApp::new(settings, store, commands, events, Some(families));
    // The arguments are this program's, not Rune's
    let run = window(app, Some(setup))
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
