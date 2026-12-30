//! A box over the window, which is darker behind it: settings, a search and what else opens
//! for a while.

use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::BoxShadow,
    },
    style::Style,
    view::{sized_box, transformed, zstack},
};

use crate::{
    arrange::{Item, Place, column},
    atoms::label::label,
    bubble::{Shape, bubble},
    pointer_area::{AreaEvent, keep_clicks, pointer_area},
    tokens::Theme,
};

/// How high a box over the window is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Height {
    /// So high.
    Always(f64),
    /// As high as what is in it, up to this.
    AtMost(f64),
}

/// `inside` in a box as `high` as that, which a press beside it asks to `on_close`.
pub fn modal_box<State, V, F>(
    inside: V,
    high: Height,
    theme: Theme,
    on_close: F,
) -> impl WidgetView<State> + use<State, V, F>
where
    State: 'static,
    V: WidgetView<State>,
    F: Fn(&mut State) + Send + Sync + 'static,
{
    let (palette, sizes) = (theme.palette, theme.spacing);
    let everywhere = || (Dim::Stretch, Dim::Stretch);
    let behind = sized_box(label(""))
        .dims(everywhere())
        .background_color(palette.dim);
    let behind = pointer_area(behind, move |state: &mut State, event| {
        if matches!(event, AreaEvent::Press { .. }) {
            on_close(state);
        }
    });
    let (height, most) = match high {
        Height::Always(height) => (Length::px(height).into(), f64::INFINITY),
        Height::AtMost(most) => (Dim::MaxContent, most),
    };
    let shape = Shape {
        max_width: sizes.drawer_width,
        corners: [sizes.drawer_radius; 4],
        background: palette.surface,
        border: (1.0, palette.drawer_border),
        tip: None,
    };
    let shadow = BoxShadow::new(palette.bg.multiply_alpha(0.6), (0.0, 4.0));
    let card = sized_box(bubble(shape, inside))
        .dims((Length::px(sizes.drawer_width), height))
        .corner_radius(Length::px(sizes.drawer_radius))
        .box_shadow(shadow.blur(Length::px(24.0)));
    let (at, over) = if sizes.drawer_top > 0.0 {
        (UnitPoint::TOP, sizes.drawer_top)
    } else {
        (UnitPoint::CENTER, 0.0)
    };
    let card = Item::new(Place::Start, keep_clicks(card)).at_most(most);
    // Moved and not with space over it, which would take the presses there
    let card = transformed(column(0.0, vec![card])).translate((0.0, over));
    zstack((behind.dims(everywhere()), card))
        .alignment(at)
        .dims(everywhere())
}
