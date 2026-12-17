//! Top-level Xilem screens: auth, main workspace, sidebar, chat pane, and overlays.

pub mod auth;
pub mod chat;
pub mod overlays;
pub mod sidebar;

use std::sync::Arc;

use tgrs_xilem_ui::{
    atoms::{divider::v_divider, status_banner::status_banner},
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{layout::Length, properties::types::CrossAxisAlignment},
    style::Style,
    view::{FlexExt, flex_col, flex_row, sized_box, task},
};

use crate::{
    bridge::run_backend,
    state::{AppState, AuthPrompt, GuiEvent},
};

/// Root Xilem view function passed to `Xilem::new_simple`.
pub fn app_logic(state: &mut AppState) -> impl WidgetView<AppState> + use<> {
    let theme = state.theme;

    // Spawn the Tokio backend once via Xilem's `task` view (live TDLib or `--demo`).
    let backend_task = task(
        |proxy, state: &mut AppState| {
            let settings = state.settings.clone();
            let store = Arc::clone(&state.store);
            let rx = state.backend_rx.take();
            let demo = state.demo;
            async move {
                if let Some(rx) = rx {
                    run_backend(settings, store, demo, rx, proxy).await;
                }
            }
        },
        |state: &mut AppState, event: GuiEvent| {
            state.handle_event(event);
        },
    );

    let body: Box<xilem::AnyWidgetView<AppState>> = if state.auth == AuthPrompt::Ready {
        main_workspace(state, theme).boxed()
    } else {
        auth::auth_screen(state, theme).boxed()
    };

    let status = state
        .status
        .as_ref()
        .map(|(msg, is_err)| status_banner(msg.clone(), *is_err, theme));

    let ui = flex_col((body.flex(1.0), status))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(0.0))
        .background_color(theme.palette.bg);
    xilem::core::fork(ui, backend_task)
}

fn main_workspace(state: &mut AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let folders_rail = sidebar::folders_rail_view(state, theme);
    let sidebar = sidebar::sidebar_view(state, theme);
    let chat = chat::chat_pane_view(state, theme);
    let overlay = overlays::overlay_view(state).map(|o| {
        flex_row((v_divider(theme), sized_box(o).width(Length::px(340.0))))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(0.0))
    });

    flex_row((
        sized_box(folders_rail).width(Length::px(68.0)),
        v_divider(theme),
        sized_box(sidebar).width(Length::px(state.settings.gui.sidebar_width)),
        v_divider(theme),
        chat.flex(1.0),
        overlay,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(0.0))
}
