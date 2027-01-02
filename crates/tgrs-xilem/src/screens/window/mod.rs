//! What is around the app: the bar at the top of a window without a frame by the desktop, and
//! the edges to size it by.

use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{window_corners::window_corners, window_edges::window_edges},
    molecules::title_bar::{TitleButton, title_bar},
};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::types::CrossAxisAlignment,
    },
    style::Style,
    view::{FlexExt, flex_col, zstack},
};

use crate::state::AppState;

#[cfg(test)]
mod tests;

/// The bar at the top of the window.
fn bar(state: &AppState) -> impl WidgetView<AppState> + use<> {
    let look = state.window_look;
    let (drawn, label) = if look.maximized {
        (Icon::WindowRestore, t!("window-restore"))
    } else {
        (Icon::WindowMaximize, t!("window-maximize"))
    };
    let buttons = [
        (Icon::WindowMinimize, t!("window-minimize")),
        (drawn, label),
        (Icon::WindowClose, t!("window-close")),
    ];
    let buttons = buttons.map(|(icon, label)| TitleButton {
        icon: icon.path(),
        label,
    });
    title_bar(look.active, buttons, state.theme, |state: &mut AppState| {
        state.running = false;
    })
}

/// `app` in the window, with what is around it if that is tgrs's to draw.
pub(super) fn framed<V: WidgetView<AppState>>(
    app: V,
    state: &AppState,
) -> impl WidgetView<AppState> + use<V> {
    let bar = state.has_title().then(|| bar(state));
    let floats = bar.is_some() && !state.window_look.maximized;
    let edges = if floats { window_edges() } else { Vec::new() };
    let corners = (floats && state.rounds).then(|| window_corners().dims(Dim::Stretch));
    let all = flex_col((bar, app.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO);
    zstack((all, edges, corners))
}
