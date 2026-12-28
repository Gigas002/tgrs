//! `tgrs-gpui`: GPUI-based graphical Telegram client sharing `tgrs-core`, `tgrs-tdlib`, and `tgrs-app`.

use tgrs_i18n::t;

mod app;
mod cli;
mod screens;

use std::{process::ExitCode, sync::Arc};

use clap::Parser;
use gpui::{AppContext, Bounds, WindowBounds, WindowOptions, px, size};
use gpui_component::Root;
use tgrs_app::{
    bridge::{RunningBackend, run_logout, spawn_backend},
    settings::SharedSettings,
};
use tgrs_assets::Icon;
use tgrs_assets::fonts::{Fonts, SIGNS};
use tgrs_client::store::Store;
use tgrs_gpui_ui::{
    icons::Icons,
    tokens::{NightPalette, Space, install_fallback, install_theme},
};

use crate::{
    app::{TelegramApp, bind_app_keys},
    cli::{Cli, Command},
};

/// A message's text, in rems (`text_sm`).
const BODY_REMS: f32 = 0.875;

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
    let tokens = settings.theme.tokens.clone();
    NightPalette::install(|name| tokens.color(name));
    Space::install(|name| tokens.size(name));
    let win_w = settings.gui.window_width as f32;
    let win_h = settings.gui.window_height as f32;

    gpui_platform::application()
        .with_assets(Icons {
            source: |path| Icon::at(path).map(Icon::svg),
        })
        .run(move |cx| {
            gpui_component::init(cx);
            let mut fonts =
                Fonts::load(&settings.theme.fonts.family, &settings.theme.fonts.fallback);
            install_fallback(fonts.families().into_iter().skip(1).collect());
            // GPUI finds the others itself
            if let Err(e) = cx.text_system().add_fonts(vec![SIGNS.into()]) {
                eprintln!("tgrs-gpui: warning: can't load the font of signs: {e:?}");
            }
            install_theme(
                fonts.text().unwrap_or_default(),
                fonts.code().unwrap_or_default(),
                tokens.size("text.body") * 16.0 / 14.0,
                cx,
            );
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
                    // What is sized in rems (text) follows the font size
                    window.set_rem_size(px(tokens.size("text.body") / BODY_REMS));
                    let events = events.take().expect("window opened once");
                    let app = cx
                        .new(|cx| TelegramApp::new(settings, store, commands, events, window, cx));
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

#[cfg(test)]
mod tests {
    use tgrs_app::theme::Theme;

    use super::*;

    #[test]
    fn every_token_of_the_design_system_exists() {
        let tokens = Theme::default().tokens;
        NightPalette::install(|name| tokens.color(name));
        Space::install(|name| tokens.size(name));
        assert_ne!(NightPalette::peer(1), NightPalette::peer(2));
    }
}
