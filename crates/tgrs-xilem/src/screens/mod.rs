//! The Xilem screens: sign-in, the workspace (folders rail, chat list, chat pane) and the
//! side panel (the open menu, the picker or the drawer), each drawing a session view model.

pub mod auth;
mod buttons;
pub mod chat;
mod fields;
pub mod overlays;
mod qr;
pub mod sidebar;

use tgrs_app::{
    session::{
        Action,
        view_model::{ReadMark, layout::ToastAt},
    },
    theme::panels::{Panel, Side},
};
use tgrs_xilem_ui::{
    atoms::{
        divider::{h_divider, v_divider},
        label::label,
        line::line,
        message_time::Marks,
        splitter::{SplitterEvent, splitter},
        status_banner::status_banner,
    },
    focus::focus_scope,
    tokens::Theme,
};
use xilem::{
    Color, WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{
        FlexExt, ZStackExt, ZStackItem, flex_col, flex_row, resize_observer, sized_box, task,
        transformed, zstack,
    },
};

use crate::{
    bridge::run_backend,
    state::{AppState, XEvent},
};

/// A view of any kind.
type Any = Box<xilem::AnyWidgetView<AppState>>;

/// What a press does: `action`.
fn act(action: Action) -> impl Fn(&mut AppState) + Send + Sync + 'static {
    move |state: &mut AppState| state.dispatch(action.clone())
}

/// The check marks of a message.
fn marks(read: ReadMark) -> Option<Marks> {
    read.icon().map(|icon| Marks {
        path: icon.path(),
        two: read == ReadMark::Read,
    })
}

/// A panel's `title`, and `gap` under it the `subtitle` in `color` unless it is empty.
fn titles(
    title: &str,
    (subtitle, color): (&str, Color),
    gap: f64,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let faces = theme.faces;
    let title = line(title, faces.panel_title, theme.palette.text_primary);
    let subtitle = Some(subtitle).filter(|subtitle| !subtitle.is_empty());
    let subtitle = subtitle.map(|words| line(words, faces.panel_subtitle, color));
    flex_col((title, subtitle))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(gap))
        .height(Dim::MaxContent)
}

/// A panel beside the chat.
struct Beside {
    view: Any,
    /// How wide it is, with what sizes it.
    width: f64,
    /// A line is between it and what is next to it, where there is no space for it.
    lined: bool,
}

/// `view` as a panel at the left or right `side` of the window, with what is dragged to size it.
fn beside(state: &AppState, view: Any, panel: Panel, side: Side, theme: Theme) -> Beside {
    /// Where no width of its own is left for the splitter, it is over the panel, as wide as this
    /// for the mouse.
    const EDGE: f64 = 4.0;

    let palette = theme.palette;
    let size = state
        .session
        .panel_width(&state.settings.theme.panels, panel);
    let own = theme.spacing.splitter;
    let (width, fills) = if own > 0.0 {
        (own, [palette.surface, palette.accent])
    } else {
        (EDGE, [Color::TRANSPARENT; 2])
    };
    let handle = splitter(
        width,
        fills,
        move |state: &mut AppState, event| match event {
            SplitterEvent::Taken => {
                let panels = &state.settings.theme.panels;
                state.panel_was = state.session.panel_width(panels, panel);
            }
            SplitterEvent::Dragged(by) => {
                let by = if side == Side::Right { -by } else { by };
                let width = state.panel_was + by as f32;
                state.dispatch(Action::ResizePanel { panel, width });
            }
            SplitterEvent::Reset => state.dispatch(Action::ResetPanelSizes),
        },
    );
    let size = f64::from(size);
    let view = view.dims((Length::px(size), Dim::Stretch));
    let view = if own > 0.0 {
        let line = v_divider(theme);
        let (before, after) = if side == Side::Right {
            (Some(handle), None)
        } else {
            (None, Some(handle))
        };
        // The line is a part of the panel
        let at = if side == Side::Right {
            UnitPoint::LEFT
        } else {
            UnitPoint::RIGHT
        };
        flex_row((before, zstack((view, line.alignment(at))), after))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::ZERO)
            .boxed()
    } else {
        let at = if side == Side::Right {
            UnitPoint::LEFT
        } else {
            UnitPoint::RIGHT
        };
        zstack((view, handle.alignment(at))).boxed()
    };
    Beside {
        view,
        width: size + own,
        // The rail has another color
        lined: panel != Panel::Folders,
    }
}

/// The lines between the `panels` at `side` and what is next to them, over that, where the
/// theme has no space between them.
fn lines_beside(panels: &[Beside], side: Side, theme: Theme) -> Vec<ZStackItem<Any, AppState, ()>> {
    if theme.spacing.splitter > 0.0 {
        return Vec::new();
    }
    let mut end = 0.0;
    let mut lines = Vec::new();
    for panel in panels {
        end += panel.width;
        if panel.lined {
            let (at, x) = match side {
                Side::Right => (UnitPoint::RIGHT, -end),
                _ => (UnitPoint::LEFT, end),
            };
            let line = transformed(v_divider(theme)).translate((x, 0.0));
            lines.push(line.boxed().alignment(at));
        }
    }
    lines
}

/// `view` as a bar `high` pixels high, or as high as it is.
fn bar(
    view: impl WidgetView<AppState>,
    high: Option<f32>,
    theme: Theme,
) -> impl WidgetView<AppState> {
    let high = high.map_or(Dim::MaxContent, |high| Length::px(f64::from(high)).into());
    sized_box(view)
        .dims((Dim::Stretch, high))
        .background_color(theme.palette.surface)
}

/// `view` as a [`bar`] at the top or bottom `side`, with a line in it to the rest.
fn across(
    view: impl WidgetView<AppState>,
    high: Option<f32>,
    side: Side,
    theme: Theme,
) -> impl WidgetView<AppState> {
    let line = Length::px(1.0);
    let (at, beside) = match side {
        Side::Top => (UnitPoint::BOTTOM, Padding::bottom(line)),
        _ => (UnitPoint::TOP, Padding::top(line)),
    };
    let view = sized_box(view).padding(beside);
    let view = match high {
        Some(_) => view.dims((Dim::Stretch, Dim::Stretch)),
        None => view.dims((Dim::Stretch, Dim::MaxContent)),
    };
    zstack((bar(view, high, theme), h_divider(theme).alignment(at)))
}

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
        auth::auth_screen(state).boxed()
    };
    let countries = auth::countries::country_box(state);
    let modal = overlays::modal_overlay(state);
    let panels = &state.settings.theme.panels;
    let place = panels.get(Panel::Status);
    let status = state.session.status_shown(panels).map(|status| {
        let status = status_banner(status.text.clone(), status.is_error, theme);
        across(status, Some(place.size), place.side, theme)
    });
    let (over, under) = match place.side {
        Side::Top => (status, None),
        _ => (None, status),
    };

    let main_col = flex_col((over, body.flex(1.0), under))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .background_color(theme.palette.bg);
    let toast = status_toast(state, ToastAt::Window, theme);
    let toast = toast.map(|toast| toast.alignment(UnitPoint::BOTTOM));
    let middle = status_toast(state, ToastAt::Middle, theme);
    let layered = zstack((main_col, countries, modal, toast, middle));
    let sized = resize_observer(|state: &mut AppState, size| state.size = size, layered);
    let ui = focus_scope(sized);
    xilem::core::fork(ui, backend_task)
}

/// The floating notice if it is `there`.
fn status_toast(
    state: &AppState,
    there: ToastAt,
    theme: Theme,
) -> Option<impl WidgetView<AppState> + use<>> {
    let panels = &state.settings.theme.panels;
    // The chat is beside its list however wide the window is
    let toast = state.session.status_toast(panels, f32::INFINITY);
    let (_, status) = toast.filter(|(at, _)| *at == there)?;
    let (bg, fg) = if status.is_error {
        (theme.palette.danger, theme.palette.accent_fg)
    } else {
        (theme.palette.surface_elevated, theme.palette.text_primary)
    };
    let text = label(status.text.clone())
        .text_size(theme.typography.small)
        .color(fg);
    let pill = sized_box(text)
        .padding(Padding::from_vh(Length::px(6.0), Length::px(14.0)))
        .background_color(bg)
        .corner_radius(Length::px(18.0));
    let under = if there == ToastAt::Middle { 0.0 } else { 20.0 };
    Some(sized_box(pill).padding(Padding {
        bottom: Length::px(under),
        ..Padding::ZERO
    }))
}

fn main_workspace(state: &mut AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    state.chat_list = Some(state.session.chat_list_vm());
    let left = panels_beside(state, Side::Left, theme);
    let right = panels_beside(state, Side::Right, theme);
    let lines = [(&left, Side::Left), (&right, Side::Right)];
    let lines = lines.map(|(panels, side)| lines_beside(panels, side, theme));
    let views = |panels: Vec<Beside>| panels.into_iter().map(|panel| panel.view);
    let left: Vec<_> = views(left).collect();
    let right: Vec<_> = views(right).rev().collect();
    let chat = chat::chat_pane_view(state, theme);
    let panels = flex_row((left, chat.flex(1.0), right))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO);
    let [left, right] = lines;
    zstack((panels, left, right))
}

/// The panels at the left or right `side` of the window, from its edge inwards.
fn panels_beside(state: &mut AppState, side: Side, theme: Theme) -> Vec<Beside> {
    let places = state.settings.theme.panels.clone();
    let panels = state.session.panels_at(&places, side);
    // Xilem draws no popovers: menus and the picker have the place of the info panel
    let popover = overlays::is_popover_open(state);
    let shown = |panel| panels.contains(&panel) || (panel == Panel::Info && popover);
    let panels = places.at(side, shown);
    let mut drawn = Vec::new();
    for panel in panels {
        let view = match panel {
            Panel::Folders => Some(sidebar::folders_rail_view(state, theme).boxed()),
            Panel::Chats => Some(sidebar::sidebar_view(state, theme)),
            Panel::Info => overlays::side_panel(state),
            Panel::Header | Panel::Pinned | Panel::Composer | Panel::Status => None,
        };
        drawn.extend(view.map(|view| beside(state, view, panel, side, theme)));
    }
    drawn
}
