//! `tgrs-egui`: egui-based graphical Telegram client sharing `tgrs-core`, `tgrs-tdlib`, and
//! `tgrs-app`.

mod app;
mod cli;
mod clipboard;
mod keys;
mod screens;

use std::{process::ExitCode, sync::Arc};

use clap::Parser;
use tgrs_app::{
    bridge::{RunningBackend, run_logout, spawn_backend},
    settings::SharedSettings,
    theme::Theme,
};
use tgrs_assets::{
    Icon,
    fonts::{FontFile, Fonts},
};
use tgrs_client::store::Store;
use tgrs_egui_ui::{
    icons::install_icons,
    tokens::{self, NightPalette, Size, install_theme},
};
use tgrs_i18n::t;

use crate::{
    app::TelegramApp,
    cli::{Cli, Command},
};

/// Fills the design system in with the shared tokens and icons.
fn install_design(theme: &Theme) {
    let tokens = &theme.tokens;
    NightPalette::install(|name| tokens.color(name));
    Size::install(|name| tokens.size(name));
    install_icons(Icon::ALL.iter().map(|icon| (icon.path(), icon.svg())));
}

/// The fonts the theme asks for.
fn fonts(theme: &Theme) -> tokens::Fonts {
    let mut fonts = Fonts::load(&theme.fonts.family, &theme.fonts.fallback);
    let (text, code) = (fonts.text(), fonts.code());
    let rest: Vec<_> = fonts.families().into_iter().skip(1).collect();
    let mut font = |family: &str, bold| fonts.font(family, bold).map(font_file);
    tokens::Fonts {
        text: text.as_deref().and_then(|family| font(family, false)),
        bold: text.as_deref().and_then(|family| font(family, true)),
        code: code.as_deref().and_then(|family| font(family, false)),
        fallback: rest
            .iter()
            .filter_map(|family| font(family, false))
            .collect(),
    }
}

fn font_file(file: FontFile) -> tokens::FontFile {
    tokens::FontFile {
        data: file.data,
        index: file.index,
        axes: file.axes,
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let settings = match SharedSettings::resolve(cli.overrides(), &|k| std::env::var_os(k)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("tgrs-egui: {e}");
            return ExitCode::FAILURE;
        }
    };

    let _log_guard = match tgrs_app::logger::init(&settings.logging, cli.command.is_some()) {
        Ok(guard) => Some(guard),
        Err(e) => {
            eprintln!("tgrs-egui: warning: failed to start logger: {e}");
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
                eprintln!("tgrs-egui: {e}");
                ExitCode::FAILURE
            }
        };
    }

    let store = Arc::new(Store::default());
    let RunningBackend {
        commands,
        mut events,
        thread,
    } = spawn_backend(settings.clone(), Arc::clone(&store), cli.demo);
    let size = [settings.gui.window_width, settings.gui.window_height].map(|side| side as f32);
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_app_id("tgrs-egui")
            .with_inner_size(size),
        // `keys` does what they are for
        clipboard_shortcuts: false,
        // The settings name the fonts
        system_font_fallback: false,
        ..Default::default()
    };
    let run = eframe::run_native(
        "tgrs-egui",
        options,
        Box::new(move |cc| {
            install_design(&settings.theme);
            install_theme(&cc.egui_ctx, fonts(&settings.theme));
            cc.egui_ctx.add_plugin(clipboard::Copying);
            // egui draws only when something happens: the backend's events have to wake it
            let (sender, received) = std::sync::mpsc::channel();
            let ctx = cc.egui_ctx.clone();
            std::thread::Builder::new()
                .name("tgrs-events".into())
                .spawn(move || {
                    while let Some(event) = events.blocking_recv() {
                        if sender.send(event).is_err() {
                            break;
                        }
                        ctx.request_repaint();
                    }
                })?;
            Ok(Box::new(TelegramApp::new(
                settings, store, commands, received,
            )))
        }),
    );
    thread.stop();
    match run {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("tgrs-egui: {e}");
            ExitCode::FAILURE
        }
    }
}
