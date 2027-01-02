//! The bar at the top of a window with a frame of its own, as Telegram Desktop has one
//! (`Ui::Platform::DefaultTitleWidget`).

use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::types::CrossAxisAlignment,
    },
    style::Style,
    view::{FlexExt, flex_row, sized_box},
};

use crate::{
    atoms::{
        pointed::pointed,
        window_part::{Part, window_part},
    },
    icons::svg_icon,
    tokens::Theme,
};

/// The drawing of a button, whose lines are in the middle of it.
const ICON: f64 = 24.0;

/// A button of a [`title_bar`]: the SVG on it, and what it says to whom can't see that.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TitleButton<'a> {
    /// The path of the SVG.
    pub icon: &'static str,
    /// What it does, in words.
    pub label: &'a str,
}

/// The bar with the buttons to put the window away, to let it fill the screen and to close it,
/// which does `on_close`; the rest of it moves the window. That is the one that is used if
/// `active`.
pub fn title_bar<State: 'static, F>(
    active: bool,
    [minimize, maximize, close]: [TitleButton<'_>; 3],
    theme: Theme,
    on_close: F,
) -> impl WidgetView<State> + use<State, F>
where
    F: Fn(&mut State) + Clone + Send + Sync + 'static,
{
    let (palette, sizes) = (theme.palette, theme.spacing);
    let fill = if active {
        palette.title
    } else {
        palette.title_inactive
    };
    let grip = window_part(Part::Grip, "", [fill; 2], on_close.clone());
    let button = |part, button: TitleButton<'_>| {
        let (hovered, behind) = if part == Part::Close {
            (palette.title_close_icon, palette.title_close)
        } else {
            (palette.title_icon_hover, palette.title_hover)
        };
        let room = window_part(part, button.label, [fill, behind], on_close.clone());
        let room = sized_box(room).dims((Length::px(sizes.title_button), Dim::Stretch));
        let icons = [palette.title_icon, hovered].map(|color| svg_icon(button.icon, color, ICON));
        pointed(room, icons)
    };
    let buttons = (
        button(Part::Minimize, minimize),
        button(Part::Maximize, maximize),
        button(Part::Close, close),
    );
    flex_row((grip.flex(1.0), buttons))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .dims((Dim::Stretch, Length::px(sizes.title_bar)))
}
