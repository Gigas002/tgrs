//! The buttons beside a message and at its corners, for what its menu does, too.

use xilem::{
    AnyWidgetView, Color, WidgetView,
    masonry::{
        kurbo::{Point, Rect, Size},
        layout::{Length, UnitPoint},
        properties::{BoxShadow, Padding},
    },
    style::Style,
    view::{ScrollDirection, ZStackExt, sized_box, virtual_scroll, zstack},
};

use super::menu::{EMOJI, HOVERED};
use crate::{
    atoms::{
        attached::attached,
        line::{emoji_letter, line},
        over::At,
        pointed::pointed,
        pressable::{Fill, pressable},
    },
    icons::svg_icon,
    pointer_area::keep_clicks,
    tokens::{Face, Theme, sides},
};

/// How large the round button is, and what is on it.
const SHARE: [f64; 2] = [31.0, 24.0];
/// How far it is beside the bubble.
const LEFT: f64 = 13.0;
/// How far it is over the lower edge of that, if this is high enough.
const BOTTOM: f64 = 5.0;

/// The button to react, and how large the emoji on it is.
const REACT: [f64; 2] = [36.0, 32.0];
const REACT_IMAGE: f64 = 22.0;
/// What is seen of that until the pointer is over it.
const SMALL: f64 = 2.0 / 3.0;
/// How much higher it gets then, with more reactions in it, which are this far from each other.
pub const OPENS: f64 = 100.0;
const EACH: f64 = 28.0;
/// How far its middle is beside the bubble, and over the lower edge of that.
const REACT_MIDDLE: [f64; 2] = [7.0, 9.0];
/// How high the button to reply is, and the space at the sides of its text.
const REPLY: [f64; 2] = [20.0, 6.0];
/// How far its middle is over the upper edge of the bubble.
const REPLY_MIDDLE: f64 = 2.0;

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
            ripple: theme.ripple(theme.palette.file_in_wave),
        };
        keep_clicks(pressable(image, fill, Some(on_press)))
    });
    attached(bubble, zstack((button,)), |bubble: Size, button: Size| {
        let over = ((bubble.height - button.height) / 2.0).clamp(0.0, BOTTOM);
        let top = bubble.height - button.height - over;
        Point::new(bubble.width + LEFT, top)
    })
}

/// Where the button to react is at the lower edge of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReactAt {
    /// At the left corner of a bubble: one of the user's own.
    Left,
    /// At its right corner.
    Right,
    /// There, with a [button beside it](with_share).
    BesideShare,
    /// On what has no bubble, at the right of that.
    On,
}

impl ReactAt {
    /// Where the button is of what is at this place, if it `opens_up`, or down.
    pub fn of(self, shown: Rect, opens_up: bool) -> At {
        let [beside, _] = REACT_MIDDLE;
        let (x, with) = match self {
            Self::Left => (shown.x0 - beside, 0.5),
            Self::Right => (shown.x1 + beside, 0.5),
            Self::BesideShare => (shown.x1, 0.5),
            Self::On => (shown.x1, 1.0),
        };
        let [top, bottom] = react_heights(shown);
        let (y, edge) = if opens_up { (bottom, 1.0) } else { (top, 0.0) };
        At {
            point: Point::new(x, y),
            with: [with, edge],
        }
    }
}

/// Between which heights the button to react is, of what is at this place.
pub fn react_heights(shown: Rect) -> [f64; 2] {
    let middle = shown.y1 - REACT_MIDDLE[1];
    [middle - REACT[1] / 2.0, middle + REACT[1] / 2.0]
}

/// Where the button to reply is, for a bubble at this place: it ends where the button to react
/// would, and then half of itself before that.
pub fn reply_at(bubble: Rect) -> At {
    let right = bubble.x1 + REACT_MIDDLE[0] + REACT[0] / 2.0;
    At {
        point: Point::new(right, bubble.y0 - REPLY_MIDDLE - REPLY[0] / 2.0),
        with: [1.5, 0.0],
    }
}

/// The button to react to a message.
#[derive(Debug, Clone, Copy)]
pub struct ReactButton {
    /// What one can react with. The first is on the button.
    pub emoji: &'static [&'static str],
    /// How much of it is there, from 0 to 1.
    pub shown: f64,
    /// How far it is open, so that all of them are seen.
    pub open: f64,
    /// It opens up, and not down.
    pub opens_up: bool,
}

/// That button; `press` is what each emoji does.
pub fn react_button<State, F>(
    button: ReactButton,
    theme: Theme,
    press: F,
) -> impl WidgetView<State> + use<State, F>
where
    State: 'static,
    F: Fn(&mut State, &'static str) + Clone + Send + Sync + 'static,
{
    let [width, height] = REACT;
    let high = height + OPENS * button.open;
    let scale = SMALL + (1.0 - SMALL) * button.open;
    let (wide, less) = (width * scale, (1.0 - scale) * height);
    let behind = zstack::<State, (), _>(()).dims((Length::px(wide), Length::px(high - less)));
    let behind = raised(behind, height * scale, button.shown, &theme);
    let color = seen(theme.palette.text_primary, button.shown);
    let emoji = button.emoji;
    let tile = move |at: usize, scale: f64| {
        let emoji = emoji.get(at).copied().unwrap_or_default();
        let press = press.clone();
        reaction(emoji, scale, color, move |state: &mut State| {
            press(state, emoji);
        })
    };
    let (shown, at): (Box<AnyWidgetView<State>>, _) = if button.open > 0.0 {
        let last = emoji.len().saturating_sub(1);
        // The first stays where it is while it opens, and nothing is seen beyond the other end
        let (direction, at) = if button.opens_up {
            (ScrollDirection::BottomToTop, UnitPoint::BOTTOM)
        } else {
            (ScrollDirection::TopToBottom, UnitPoint::TOP)
        };
        let edge = height - EACH;
        let list = virtual_scroll(emoji.len(), move |_: &mut State, at: usize| {
            let [top, bottom] = match direction {
                ScrollDirection::BottomToTop => [last, 0],
                _ => [0, last],
            };
            let room = |is_edge| Length::px(if is_edge { edge } else { 0.0 });
            sized_box(tile(at, 1.0)).padding(Padding {
                top: room(at == top),
                bottom: room(at == bottom),
                ..Padding::ZERO
            })
        });
        let list = list.direction(direction);
        let size = (Length::px(width), Length::px(high - less / 2.0));
        (sized_box(list).dims(size).boxed(), at)
    } else {
        (tile(0, scale).boxed(), UnitPoint::CENTER)
    };
    zstack((behind, shown.alignment(at)))
        .alignment(UnitPoint::CENTER)
        .dims((Length::px(width), Length::px(high)))
}

/// An `emoji` of a [`react_button`] in this `color`, a part of its size.
fn reaction<State, F>(
    emoji: &'static str,
    scale: f64,
    color: Color,
    press: F,
) -> impl WidgetView<State> + use<State, F>
where
    State: 'static,
    F: Fn(&mut State) + Send + Sync + 'static,
{
    let room = || (Length::px(REACT[0]), Length::px(EACH));
    let letter = |scale: f64| {
        let face = Face::new(None, (REACT_IMAGE * EMOJI * scale) as f32, false);
        let letter = emoji_letter(emoji, face, color, Color::TRANSPARENT);
        zstack((letter,)).alignment(UnitPoint::CENTER).dims(room())
    };
    let button = pressable(
        zstack::<State, (), _>(()).dims(room()),
        Fill::NONE,
        Some(press),
    );
    pointed(button, [letter(scale), letter(scale * HOVERED)])
}

/// The button that `says` to reply to a message, of which so much is there, from 0 to 1.
pub fn reply_button<State, F>(
    says: &str,
    shown: f64,
    theme: Theme,
    press: F,
) -> impl WidgetView<State> + use<State, F>
where
    State: 'static,
    F: Fn(&mut State) + Send + Sync + 'static,
{
    let [height, side] = REPLY;
    let words = line(says, theme.faces.time, seen(theme.palette.meta_in, shown));
    let words = zstack((words,))
        .alignment(UnitPoint::CENTER)
        .padding(sides([side, 0.0]))
        .height(Length::px(height));
    raised(
        pressable(words, Fill::NONE, Some(press)),
        height,
        shown,
        &theme,
    )
}

/// `color` on a button of which so much is there.
fn seen(color: Color, shown: f64) -> Color {
    color.multiply_alpha(shown as f32)
}

/// `view` in a button that is over other messages, of which so much is there; the lesser side of
/// it is so long.
fn raised<State: 'static, V: WidgetView<State>>(
    view: V,
    side: f64,
    shown: f64,
    theme: &Theme,
) -> impl WidgetView<State> + use<State, V> {
    let shadow = BoxShadow::new(seen(theme.palette.bg, shown * 0.5), (0.0, 1.0));
    sized_box(view)
        .background_color(seen(theme.palette.reactions_bg, shown))
        .corner_radius(Length::px(side / 2.0))
        .box_shadow(shadow.blur(Length::px(3.0)))
}
