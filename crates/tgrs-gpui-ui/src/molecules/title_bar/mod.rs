//! The bar at the top of a window with a frame of its own, as Telegram Desktop has one
//! (`Ui::Platform::DefaultTitleWidget`).

use gpui::{Corners, Div, Pixels, Role, Stateful, Window, WindowControlArea, div, prelude::*, px};
use gpui_component::window_corner_radii;

use crate::{
    atoms::button::icon,
    tokens::{NightPalette as P, Size},
};

/// The drawing of a button, whose lines are in the middle of it.
const ICON: f32 = 24.0;
/// The line that gpui-component draws around the window.
const LINE: Pixels = px(1.0);

/// A button of the bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleButton {
    /// Puts the window away.
    Minimize,
    /// Lets it fill the screen, or not anymore.
    Maximize,
    /// Closes it.
    Close,
}

impl TitleButton {
    fn name(self) -> &'static str {
        match self {
            Self::Minimize => "window-minimize",
            Self::Maximize => "window-maximize",
            Self::Close => "window-close",
        }
    }

    /// What Windows knows it as.
    fn area(self) -> WindowControlArea {
        match self {
            Self::Minimize => WindowControlArea::Min,
            Self::Maximize => WindowControlArea::Max,
            Self::Close => WindowControlArea::Close,
        }
    }
}

/// The corners of what fills the window: round if the window is tgrs's alone to draw and
/// doesn't touch an edge of the screen.
pub fn inner_corners(window: &Window, cx: &gpui::App) -> Corners<Pixels> {
    window_corner_radii(window, cx).map(|radius| (*radius - LINE).max(px(0.0)))
}

/// The bar, with round `corners` at its top; the buttons come to its right. The window is the
/// one that is used if `active`.
pub fn title_bar(active: bool, corners: Corners<Pixels>) -> Stateful<Div> {
    let fill = if active {
        P::title()
    } else {
        P::title_inactive()
    };
    div()
        .id("window-title")
        .w_full()
        .h(Size::title_bar())
        .flex_shrink_0()
        .flex()
        .justify_end()
        .rounded_tl(corners.top_left)
        .rounded_tr(corners.top_right)
        .bg(fill)
        .window_control_area(WindowControlArea::Drag)
}

/// This `button` of the bar with the SVG at `path`, to give a click handler to, with a round
/// corner where it is in that of the window.
pub fn title_button(
    button: TitleButton,
    path: &'static str,
    label: &str,
    corner: Pixels,
) -> Stateful<Div> {
    let (hovered, behind) = if button == TitleButton::Close {
        (P::title_close_icon(), P::title_close())
    } else {
        (P::title_icon_hover(), P::title_hover())
    };
    let name = button.name();
    let drawing = icon(path, ICON, P::title_icon());
    div()
        .id(name)
        .group(name)
        .role(Role::Button)
        .aria_label(label.to_owned())
        .w(Size::title_button())
        .h_full()
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded_tr(corner)
        .hover(move |button| button.bg(behind))
        .window_control_area(button.area())
        .child(drawing.group_hover(name, move |icon| icon.text_color(hovered)))
}
