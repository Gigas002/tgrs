//! The font of each element, from the theme.

use std::cell::RefCell;

use gpui::{FontWeight, Pixels, SharedString, Styled, px};

use super::Size;

#[cfg(test)]
mod tests;

/// The font of an element.
#[derive(Debug, Clone, PartialEq)]
pub struct Face {
    /// `None` for the family of what the element is in.
    pub family: Option<SharedString>,
    /// Its size.
    pub size: Pixels,
    /// How bold it is.
    pub weight: FontWeight,
    /// The height of its lines; `None` for that of what the element is in.
    pub line_height: Option<Pixels>,
}

impl Face {
    /// The font of `family`, `size` logical pixels big.
    pub fn new(family: Option<String>, size: f32, bold: bool) -> Self {
        Self {
            family: family.map(Into::into),
            size: px(size),
            weight: if bold {
                FontWeight::SEMIBOLD
            } else {
                FontWeight::NORMAL
            },
            line_height: None,
        }
    }

    /// The bold font of the same family.
    #[must_use]
    pub fn bold(self) -> Self {
        Self {
            weight: FontWeight::SEMIBOLD,
            ..self
        }
    }
}

/// A size of the app's font.
impl From<Pixels> for Face {
    fn from(size: Pixels) -> Self {
        Self {
            family: None,
            size,
            weight: FontWeight::NORMAL,
            line_height: None,
        }
    }
}

/// What can have a [`Face`].
pub trait Lettered: Styled {
    /// Writes in `face`; what `face` has no family for keeps the one around it.
    #[must_use]
    fn face(self, face: Face) -> Self {
        let sized = self.text_size(face.size).font_weight(face.weight);
        let spaced = match face.line_height {
            Some(height) => sized.line_height(height),
            None => sized,
        };
        match face.family {
            Some(family) => spaced.font_family(family),
            None => spaced,
        }
    }
}

impl<T: Styled> Lettered for T {}

thread_local! {
    /// GPUI draws on one thread.
    static FACES: RefCell<Option<Faces>> = const { RefCell::new(None) };
}

macro_rules! faces {
    ($($(#[$doc:meta])* $role:ident = $name:literal,)*) => {
        struct Faces {
            $($role: Face,)*
        }

        /// The fonts by what they are for.
        pub struct Typeface;

        impl Typeface {
            /// Takes every font from `face`, which knows them by the element's name. Has to
            /// run before anything is drawn, on the same thread; what is drawn after another
            /// call has its fonts.
            pub fn install(face: impl Fn(&str) -> Face) {
                FACES.set(Some(Faces { $($role: face($name),)* }));
            }

            $($(#[$doc])* pub fn $role() -> Face {
                FACES.with_borrow(|faces| {
                    let faces = faces.as_ref();
                    faces.expect("Typeface::install runs before anything is drawn").$role.clone()
                })
            })*
        }
    };
}

/// Telegram Desktop's normal text, which its other sizes are chosen for.
const THEIR_BODY: f32 = 13.0;

impl Typeface {
    /// Text that is `size` high in Telegram Desktop, in lines `line` high: as much larger or
    /// smaller than normal text here as there.
    pub fn scaled(size: f32, line: f32) -> Face {
        let scale = Size::body() / THEIR_BODY;
        Face {
            family: None,
            size: scale * size,
            weight: FontWeight::NORMAL,
            line_height: Some(scale * line),
        }
    }
}

faces! {
    /// The text of a message.
    message = "message",
    /// Who a message is from.
    sender = "sender",
    /// Times.
    time = "time",
    /// A chat's name in the list.
    chat_name = "chat_name",
    /// A chat's last message in the list.
    chat_preview = "chat_preview",
    /// The title of a panel.
    panel_title = "panel_title",
    /// The line under a panel's title.
    panel_subtitle = "panel_subtitle",
    /// A folder's name.
    folder = "folder",
    /// Text on buttons and in menus.
    button = "button",
    /// What is typed.
    input = "input",
    /// Unread counts.
    badge = "badge",
    /// Code in messages.
    code = "code",
}
