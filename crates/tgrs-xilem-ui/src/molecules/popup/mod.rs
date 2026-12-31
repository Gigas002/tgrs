//! What a button opens over the window, at itself: the emoji for example. The rest of the
//! window isn't darker, and a press there closes it.

use xilem::{
    WidgetView,
    masonry::{
        kurbo::{Rect, Size},
        layout::{Dim, Length, UnitPoint},
        properties::BoxShadow,
    },
    style::Style as _,
    view::{ZStackExt, sized_box, transformed, zstack},
};

use crate::{
    atoms::label::label,
    bubble::{Shape, bubble},
    pointer_area::{AreaEvent, keep_clicks, pointer_area},
    tokens::{Control, Style, Theme},
};

#[cfg(test)]
mod tests;

/// Between it and its button.
const GAP: f64 = 8.0;
/// Between it and the edges of the window.
const MARGIN: f64 = 8.0;
/// Around what is in it.
const PADDING: f64 = 6.0;
/// How round its corners are.
const RADIUS: f64 = 10.0;

/// Where a popup is: how far that corner of it which is at its button is from the same corner
/// of the window. So it stays at its button when the window gets another size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Corner {
    right: bool,
    bottom: bool,
    /// From the side of the window, and from its top or bottom.
    away: (f64, f64),
}

impl Default for Corner {
    /// That at the bottom right, where the buttons of the composer are.
    fn default() -> Self {
        Self {
            right: true,
            bottom: true,
            away: (MARGIN, MARGIN),
        }
    }
}

impl Corner {
    /// Of a popup of the button that is `at` this place in the `window`, into which it opens.
    pub fn of(at: Rect, window: Size) -> Self {
        let middle = at.center();
        let (right, bottom) = (
            middle.x > window.width / 2.0,
            middle.y > window.height / 2.0,
        );
        let beside = if right { window.width - at.x1 } else { at.x0 };
        let over = if bottom { window.height - at.y0 } else { at.y1 };
        Self {
            right,
            bottom,
            away: (beside, over + GAP),
        }
    }

    const fn point(self) -> UnitPoint {
        match (self.right, self.bottom) {
            (false, false) => UnitPoint::TOP_LEFT,
            (false, true) => UnitPoint::BOTTOM_LEFT,
            (true, false) => UnitPoint::TOP_RIGHT,
            (true, true) => UnitPoint::BOTTOM_RIGHT,
        }
    }

    /// How far something so `wide` is moved from the corner of the `window`, all of it inside.
    fn moved(self, wide: f64, window: Size) -> (f64, f64) {
        let (beside, over) = self.away;
        let beside = beside.min(window.width - wide - MARGIN).max(0.0);
        let into = |far: bool, by: f64| if far { -by } else { by };
        (into(self.right, beside), into(self.bottom, over))
    }
}

/// `inside`, so `wide` with what is around it, at that `corner` of the `window`. A press beside
/// it asks to `on_close` it.
pub fn popup<State, V, F>(
    inside: V,
    wide: f64,
    (corner, window): (Corner, Size),
    theme: Theme,
    on_close: F,
) -> impl WidgetView<State> + use<State, V, F>
where
    State: 'static,
    V: WidgetView<State>,
    F: Fn(&mut State) + Send + Sync + 'static,
{
    let palette = theme.palette;
    let style = theme.controls.get(Control::Menu);
    let everywhere = || (Dim::Stretch, Dim::Stretch);
    let behind = sized_box(label("")).dims(everywhere());
    let behind = pointer_area(behind, move |state: &mut State, event| {
        if matches!(event, AreaEvent::Press { .. }) {
            on_close(state);
        }
    });
    let border = Style {
        border: style.border.or(Some(palette.popover_border)),
        ..style
    };
    let border = border.line(&palette);
    let radius = style.radius.unwrap_or(RADIUS);
    let shape = Shape {
        max_width: wide,
        corners: [radius; 4],
        background: style.background.unwrap_or(palette.surface),
        border,
        tip: None,
    };
    let shadow = BoxShadow::new(palette.bg.multiply_alpha(0.5), (0.0, 4.0));
    let inside = sized_box(inside).padding(Length::px(PADDING + border.0));
    let card = sized_box(bubble(shape, inside))
        .dims((Length::px(wide), Dim::MaxContent))
        .corner_radius(Length::px(radius))
        .box_shadow(shadow.blur(Length::px(16.0)));
    let card = transformed(keep_clicks(card)).translate(corner.moved(wide, window));
    zstack((behind.dims(everywhere()), card.alignment(corner.point()))).dims(everywhere())
}
