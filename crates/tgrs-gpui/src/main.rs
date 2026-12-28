//! `tgrs-gpui`: GPUI-based graphical Telegram client sharing `tgrs-core`, `tgrs-tdlib`, and `tgrs-app`.

use tgrs_i18n::t;

mod app;
mod cli;
mod design;
mod screens;

use std::{process::ExitCode, sync::Arc};

use clap::Parser;
use gpui::{AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use gpui_component::Root;
use tgrs_app::{
    bridge::{RunningBackend, run_logout, spawn_backend},
    settings::SharedSettings,
    theme::watch::Watch,
};
use tgrs_assets::{Icon, fonts::SIGNS};
use tgrs_client::store::Store;
use tgrs_gpui_ui::icons::Icons;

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

    settings.log_warnings();

    if cli.command == Some(Command::Logout) {
        return match run_logout(&settings) {
            Ok(()) => {
                println!("{}", t!("cli-logged-out"));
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
    let (sender, themes) = std::sync::mpsc::channel();
    let watch = Watch::new(settings.theme_file.clone(), settings.dirs.home.clone());
    if let Err(e) = watch.start(move |change| sender.send(change).is_ok()) {
        eprintln!("tgrs-gpui: warning: can't watch the theme: {e}");
    }
    let win_w = settings.gui.window_width as f32;
    let win_h = settings.gui.window_height as f32;

    gpui_platform::application()
        .with_assets(Icons {
            source: |path| Icon::at(path).map(Icon::svg),
        })
        .run(move |cx| {
            gpui_component::init(cx);
            // GPUI finds the others itself
            if let Err(e) = cx.text_system().add_fonts(vec![SIGNS.into()]) {
                eprintln!("tgrs-gpui: warning: can't load the font of signs: {e:?}");
            }
            design::install(&settings.theme, cx);
            bind_app_keys(cx);

            let bounds = Bounds::centered(None, size(px(win_w), px(win_h)), cx);
            let mut received = Some((events, themes));
            let open_task = cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    app_id: Some("tgrs-gpui".into()),
                    ..Default::default()
                },
                move |window, cx| {
                    design::install_rems(&settings.theme, window);
                    let received = received.take().expect("window opened once");
                    let app = cx.new(|cx| {
                        TelegramApp::new(settings, store, commands, received, window, cx)
                    });
                    cx.new(|cx| Root::new(app, window, cx))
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
