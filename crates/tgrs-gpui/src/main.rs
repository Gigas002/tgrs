//! `tgrs-gpui`: GPUI-based graphical Telegram client sharing `tgrs-core`, `tgrs-tdlib`, and `tgrs-app`.

mod app;
mod cli;
mod screens;

use std::{process::ExitCode, sync::Arc};

use clap::Parser;
use gpui::{AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use tgrs_app::{
    bridge::{RunningBackend, run_logout, spawn_backend},
    settings::SharedSettings,
};
use tgrs_gpui_ui::{atoms::text_input::bind_input_keys, icons::Icons};
use tgrs_tdlib::store::Store;

use crate::{
    app::{TelegramApp, bind_app_keys},
    cli::{Cli, Command},
};

fn main() -> ExitCode {
    let cli = Cli::parse();
    let settings = match SharedSettings::resolve(cli.overrides(), &|k| std::env::var_os(k)) {
        Ok(s) => s,
        Err(e) => {
            eprintln!("tgrs-gpui: {e}");
            return ExitCode::FAILURE;
        }
    };

    let _log_guard = match tgrs_app::logger::init(&settings.logging, cli.command.is_some()) {
        Ok(guard) => Some(guard),
        Err(e) => {
            eprintln!("tgrs-gpui: warning: failed to start logger: {e}");
            None
        }
    };

    if cli.command == Some(Command::Logout) {
        return match run_logout(&settings) {
            Ok(()) => {
                println!("Logged out of Telegram.");
                ExitCode::SUCCESS
            }
            Err(e) => {
                eprintln!("tgrs-gpui: {e}");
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
    let win_w = settings.gui.window_width as f32;
    let win_h = settings.gui.window_height as f32;

    gpui_platform::application()
        .with_assets(Icons)
        .run(move |cx| {
            bind_input_keys(cx);
            bind_app_keys(cx);

            let bounds = Bounds::centered(None, size(px(win_w), px(win_h)), cx);
            let mut events = Some(events);
            let open_task = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    app_id: Some("tgrs-gpui".into()),
                    ..Default::default()
                },
                move |window, cx| {
                    let events = events.take().expect("window opened once");
                    cx.new(|cx| TelegramApp::new(settings, store, commands, events, window, cx))
                },
            );
            cx.spawn(async move |_| {
                if let Err(e) = open_task.await {
                    eprintln!("tgrs-gpui: failed to open window: {e:?}");
                }
            })
            .detach();
            cx.activate(true);
        });
    thread.stop();

    ExitCode::SUCCESS
}
