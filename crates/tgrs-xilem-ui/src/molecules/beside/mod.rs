//! The buttons beside a message, for what its menu does, too.

use xilem::{
    WidgetView,
    masonry::{
        kurbo::{Point, Size},
        layout::{Length, UnitPoint},
    },
    style::Style,
    view::{sized_box, zstack},
};

use crate::{
    atoms::{
        attached::attached,
        pressable::{Fill, pressable},
    },
    icons::svg_icon,
    pointer_area::keep_clicks,
    tokens::Theme,
};

/// How large the round button is, and what is on it.
const SHARE: [f64; 2] = [31.0, 24.0];
/// How far it is beside the bubble.
const LEFT: f64 = 13.0;
/// How far it is over the lower edge of that, if this is high enough.
const BOTTOM: f64 = 5.0;

/// `bubble` with a round button beside it, if there is something for it to do: the SVG at a path
/// that is on it, and that.
pub fn with_share<State, V, F>(
    bubble: V,
    share: Option<(&'static str, F)>,
    theme: &Theme,
) -> impl WidgetView<State> + use<State, V, F>
where
    State: 'static,
    V: WidgetView<State>,
    F: Fn(&mut State) + Send + Sync + 'static,
{
    let [size, image] = SHARE;
    let button = share.map(|(path, on_press)| {
        let image = svg_icon(path, theme.palette.service_color, image);
        let image = zstack((image,)).alignment(UnitPoint::CENTER);
        let image = sized_box(image).dims((Length::px(size), Length::px(size)));
        let fill = Fill {
            colors: [theme.palette.date_pill; 2],
            corners: [size / 2.0; 4],
            bar: None,
        };
        keep_clicks(pressable(image, fill, Some(on_press)))
    });
    attached(bubble, zstack((button,)), |bubble: Size, button: Size| {
        let over = ((bubble.height - button.height) / 2.0).clamp(0.0, BOTTOM);
        let top = bubble.height - button.height - over;
        Point::new(bubble.width + LEFT, top)
    })
}
