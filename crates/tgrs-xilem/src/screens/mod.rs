//! The Xilem screens: sign-in, the workspace (folders rail, chat list, chat pane) and the
//! side panel (the open menu, the picker or the drawer), each drawing a session view model.

pub mod auth;
pub mod chat;
pub mod overlays;
pub mod sidebar;

use tgrs_app::theme::panels::Panel;
use tgrs_xilem_ui::{
    atoms::{divider::v_divider, status_banner::status_banner},
    focus::focus_scope,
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
    state::{AppState, XEvent},
};

/// Width of the side panel.
const PANEL_WIDTH: f64 = 340.0;

/// The root view.
pub fn app_logic(state: &mut AppState) -> impl WidgetView<AppState> + use<> {
    let theme = state.theme;

    let backend_task = task(
        |proxy, state: &mut AppState| {
            let backend = state.backend.take();
            async move {
                if let Some(backend) = backend {
                    run_backend(backend, proxy).await;
                }
            }
        },
        |state: &mut AppState, event: XEvent| state.handle(event),
    );

    let body: Box<xilem::AnyWidgetView<AppState>> = if state.session.auth.is_ready() {
        main_workspace(state, theme).boxed()
    } else {
        auth::auth_screen(state, theme).boxed()
    };
    let status = state
        .session
        .status
        .as_ref()
        .map(|s| status_banner(s.text.clone(), s.is_error, theme));

    let ui = focus_scope(
        flex_col((body.flex(1.0), status))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(0.0))
            .background_color(theme.palette.bg),
    );
    xilem::core::fork(ui, backend_task)
}

fn main_workspace(state: &mut AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    state.chat_list = Some(state.session.chat_list_vm());
    let folders_rail = sidebar::folders_rail_view(state, theme);
    let sidebar = sidebar::sidebar_view(state, theme);
    let chat = chat::chat_pane_view(state, theme);
    let panel = overlays::side_panel(state).map(|o| {
        flex_row((
            v_divider(theme),
            sized_box(o).width(Length::px(PANEL_WIDTH)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(0.0))
    });

    flex_row((
        sized_box(folders_rail).width(Length::px(68.0)),
        v_divider(theme),
        sized_box(sidebar).width(Length::px(f64::from(
            state.settings.theme.panels.get(Panel::Chats).size,
        ))),
        v_divider(theme),
        chat.flex(1.0),
        panel,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(0.0))
}
