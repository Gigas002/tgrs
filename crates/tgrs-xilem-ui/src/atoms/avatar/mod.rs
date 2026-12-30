//! The round picture of a person or a chat.

use xilem::{
    AnyWidgetView, Color, ImageBrush, WidgetView,
    masonry::{
        layout::{Length, UnitPoint},
        properties::Padding,
    },
    style::Style,
    view::{ZStackExt, sized_box, transformed, zstack},
};

use super::{label::label, line::line, picture::photo};
use crate::{
    icons::svg_icon,
    tokens::{self, Theme, properties::down},
};

/// Width of the ring around the dot of someone online.
const RING: f64 = 2.0;

/// What the circle shows.
#[derive(Debug, Clone, PartialEq)]
pub enum Face {
    /// Initials, or another short text.
    Text(String),
    /// A photo.
    Picture(ImageBrush),
    /// The SVG at this path, in this color.
    Icon(&'static str, Color),
}

impl Face {
    /// The `photo`, or the `initials` when there is none.
    pub fn of(photo: Option<ImageBrush>, initials: String) -> Self {
        photo.map_or(Self::Text(initials), Self::Picture)
    }
}

/// An avatar.
#[derive(Debug, Clone, PartialEq)]
pub struct Avatar {
    /// What it shows.
    pub face: Face,
    /// The circle's colors at its top and its bottom.
    pub colors: [Color; 2],
    /// The dot of someone online and the ring around it, if they are.
    pub dot: Option<[Color; 2]>,
}

/// The usual dot of someone who is `online`.
pub fn dot(online: bool, theme: Theme) -> Option<[Color; 2]> {
    online.then_some([theme.palette.online, theme.palette.surface])
}

/// An avatar `size` wide.
pub fn avatar<State: 'static>(
    avatar: Avatar,
    size: f64,
    theme: Theme,
) -> impl WidgetView<State> + use<State> {
    let (palette, sizes) = (theme.palette, theme.spacing);
    let inside: Box<AnyWidgetView<State>> = match avatar.face {
        Face::Text(words) => {
            let face = tokens::Face::new(None, (size * sizes.avatar_letters) as f32, true);
            line(&words, face, palette.accent_fg).boxed()
        }
        Face::Picture(brush) => photo(brush, [size / 2.0; 4]).boxed(),
        Face::Icon(path, color) => svg_icon(path, color, size / 2.0).boxed(),
    };
    let square = (Length::px(size), Length::px(size));
    let [top, bottom] = avatar.colors;
    let circle = zstack((inside,))
        .alignment(UnitPoint::CENTER)
        .background_gradient(down(&[(0.0, top), (1.0, bottom)]))
        .corner_radius(Length::px(size / 2.0))
        .dims(square);
    let dot = avatar.dot.map(|[color, ring]| {
        let width = sizes.online_size;
        let inner = sized_box(label(""))
            .background_color(color)
            .corner_radius(Length::px(width / 2.0))
            .dims((Length::px(width), Length::px(width)));
        let dot = sized_box(inner)
            .background_color(ring)
            .corner_radius(Length::px(width / 2.0 + RING))
            .padding(Padding::all(Length::px(RING)));
        let dot = transformed(dot).translate((RING - sizes.online_right, 0.0));
        dot.alignment(UnitPoint::BOTTOM_RIGHT)
    });
    zstack((circle, dot)).dims(square)
}
