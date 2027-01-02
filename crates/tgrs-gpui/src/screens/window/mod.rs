//! What is around the app: the bar at the top of a window without a frame by the system.

use gpui::{
    Context, Decorations, Div, Edges, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Size,
    Stateful, TitlebarOptions, Window, WindowDecorations, prelude::*, px,
};
use gpui_component::window_paddings;
use tgrs_app::theme::Theme;
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    molecules::title_bar::{TitleButton, inner_corners, title_bar, title_button},
    tokens::Size as Token,
};
use tgrs_i18n::t;

use crate::app::TelegramApp;

#[cfg(test)]
mod tests;

/// The line that gpui-component draws around a window with a shadow.
const LINE: Pixels = px(1.0);

/// What is left of a window of this `size` for the app, with these `shadows` around it and a
/// bar this `high`.
fn room(size: Size<Pixels>, shadows: Edges<Pixels>, high: Pixels) -> Size<Pixels> {
    let edge = |shadow: Pixels| {
        if shadow > px(0.0) {
            shadow + LINE
        } else {
            shadow
        }
    };
    let (x, y) = (
        edge(shadows.left) + edge(shadows.right),
        edge(shadows.top) + edge(shadows.bottom) + high,
    );
    Size {
        width: (size.width - x).max(px(0.0)),
        height: (size.height - y).max(px(0.0)),
    }
}

/// Who is to draw the frame of the window in `theme`.
pub(crate) fn decorations(theme: &Theme) -> WindowDecorations {
    if theme.window.is_framed_here() {
        WindowDecorations::Client
    } else {
        WindowDecorations::Server
    }
}

/// What the title of a new window is in `theme`.
pub(crate) fn titlebar(theme: &Theme) -> TitlebarOptions {
    TitlebarOptions {
        // Only Windows heeds it where tgrs draws the frame
        appears_transparent: theme.window.is_framed_here(),
        ..TitlebarOptions::default()
    }
}

/// The shadows around the window, which `anchored` takes for a part of it, and what to tell it
/// for this `margin` at the edges of the window, if what it places has as much space around it.
pub(crate) fn beside_shadows(margin: Pixels, window: &Window) -> (Edges<Pixels>, Pixels) {
    (
        window_paddings(window),
        margin - window.client_inset().unwrap_or_default(),
    )
}

impl TelegramApp {
    /// Whether the bar at the top of the window is tgrs's. On Linux that is up to the desktop,
    /// which the theme only asks for it.
    fn has_title(&self, window: &Window) -> bool {
        let framed = match window.window_decorations() {
            Decorations::Client { .. } => true,
            Decorations::Server => self.hides_title,
        };
        framed && !window.is_fullscreen()
    }

    /// The space for the app in `window`.
    pub(crate) fn room(&self, window: &Window) -> Size<Pixels> {
        let high = if self.has_title(window) {
            Token::title_bar()
        } else {
            px(0.0)
        };
        room(window.viewport_size(), window_paddings(window), high)
    }

    /// The bar at the top of the window, if that is tgrs's.
    pub(crate) fn render_title(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<Stateful<Div>> {
        if !self.has_title(window) {
            return None;
        }
        let corners = inner_corners(window, cx);
        let (drawn, label) = if window.is_maximized() {
            (Icon::WindowRestore, t!("window-restore"))
        } else {
            (Icon::WindowMaximize, t!("window-maximize"))
        };
        let (flat, close) = (px(0.0), corners.top_right);
        let buttons = [
            (
                TitleButton::Minimize,
                Icon::WindowMinimize,
                t!("window-minimize"),
                flat,
            ),
            (TitleButton::Maximize, drawn, label, flat),
            (
                TitleButton::Close,
                Icon::WindowClose,
                t!("window-close"),
                close,
            ),
        ];
        let buttons = buttons.map(|(button, icon, label, corner)| {
            title_button(button, icon.path(), label, corner)
                .on_mouse_down(MouseButton::Left, |_, window, cx| {
                    window.prevent_default();
                    // Windows presses its buttons itself
                    if !cfg!(windows) {
                        cx.stop_propagation();
                    }
                })
                .when(!cfg!(windows), |shown| {
                    shown.on_click(move |_, window, _| match button {
                        TitleButton::Minimize => window.minimize_window(),
                        TitleButton::Maximize => window.zoom_window(),
                        TitleButton::Close => window.remove_window(),
                    })
                })
        });
        let bar = title_bar(window.is_window_active(), corners).children(buttons);
        // Windows does these itself too
        let bar = bar.when(!cfg!(windows), |bar| {
            bar.on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, event: &MouseDownEvent, window, _| {
                    this.title_held = event.click_count == 1;
                    if event.click_count == 2 {
                        window.zoom_window();
                    }
                }),
            )
            .on_mouse_down(MouseButton::Right, |event, window, _| {
                window.show_window_menu(event.position);
            })
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, _| {
                let held = std::mem::take(&mut this.title_held);
                if held && event.pressed_button == Some(MouseButton::Left) {
                    window.start_window_move();
                }
            }))
        });
        Some(bar)
    }
}
