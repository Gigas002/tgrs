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
    bridge::{RunningBackend, run_logout, spawn_backend},
    settings::SharedSettings,
    theme::Theme,
};
use tgrs_assets::{Icon, fonts::Fonts};
use tgrs_client::store::Store;
use tgrs_i18n::t;
use tgrs_rune_ui::{
    icons::install_icons,
    tokens::{NightPalette, Size},
};

use crate::{
    app::{Families, TelegramApp, poll, setup, view},
    cli::{Cli, Command},
};

/// Fills the design system in with the shared tokens and icons.
fn install_design(theme: &Theme) {
    let tokens = &theme.tokens;
    NightPalette::install(|name| tokens.color(name));
    Size::install(|name| tokens.size(name));
    install_icons(Icon::ALL.iter().map(|icon| (icon.path(), icon.svg())));
}

/// The fonts the theme asks for, and their families; Rune looks for no others. They are
/// used until the program ends, and stay mapped into memory as long.
fn fonts(theme: &Theme) -> (&'static [&'static [u8]], Families) {
    rune::text::set_system_fonts(false);
    let mut fonts = Fonts::load(&theme.fonts.family, &theme.fonts.fallback);
    let files: Vec<&[u8]> = fonts
        .files()
        .into_iter()
        .map(|file| (**Box::leak(Box::new(file))).as_ref())
        .collect();
    let families = Families {
        text: fonts.families(),
        code: fonts.code().unwrap_or_default(),
        emoji: fonts.emoji(),
    };
    (files.leak(), families)
}

/// The window over `app`, with text in `fonts`, which `setup` makes ready.
fn window(
    app: TelegramApp,
    fonts: &'static [&'static [u8]],
    setup: Option<fn(&mut TelegramApp, Waker)>,
) -> App<TelegramApp> {
    let gui = &app.settings.gui;
    let size = (gui.window_width as f32, gui.window_height as f32);
    AppSpec {
        setup,
        poll: Some(poll),
        fonts,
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

    install_design(&settings.theme);
    let store = Arc::new(Store::default());
    let RunningBackend {
        commands,
        events,
        thread,
    } = spawn_backend(settings.clone(), Arc::clone(&store), cli.demo);
    let (files, families) = fonts(&settings.theme);
    let app = TelegramApp::new(settings, store, commands, events, Some(families));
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
