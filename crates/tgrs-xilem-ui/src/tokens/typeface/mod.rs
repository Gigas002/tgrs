//! The font of each element, from the theme.

use xilem::{FontWeight, masonry::parley::FontFamily};

use super::font::{kept, own_family};

/// The font of an element.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Face {
    /// `None` for the families of all text.
    own: Option<&'static str>,
    /// Its size.
    pub size: f32,
    /// How bold it is.
    pub weight: FontWeight,
    /// The height of its lines; `None` for the font's own.
    pub line: Option<f32>,
}

impl Face {
    /// The font of `family`, `size` logical pixels big; the families of all text if it has
    /// none of its own.
    pub fn new(family: Option<&str>, size: f32, bold: bool) -> Self {
        let face = Self {
            own: family.map(kept),
            size,
            weight: FontWeight::NORMAL,
            line: None,
        };
        if bold { face.bold() } else { face }
    }

    /// The bold font of the same family.
    #[must_use]
    pub const fn bold(self) -> Self {
        Self {
            weight: FontWeight::SEMI_BOLD,
            ..self
        }
    }

    /// The same font, `size` logical pixels big.
    #[must_use]
    pub const fn sized(self, size: f32) -> Self {
        Self { size, ..self }
    }

    /// The same font in lines `line` high.
    #[must_use]
    pub const fn in_lines(self, line: f32) -> Self {
        Self {
            line: Some(line),
            ..self
        }
    }

    /// The families it is drawn with, the first that has a character first.
    pub fn family(&self) -> FontFamily<'static> {
        own_family(self.own)
    }
}

macro_rules! faces {
    ($($(#[$doc:meta])* $role:ident = $name:literal,)*) => {
        /// The fonts by what they are for.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct Faces {
            $($(#[$doc])* pub $role: Face,)*
        }

        impl Faces {
            /// Takes every font from `face`, which knows them by the element's name.
            pub fn new(face: impl Fn(&str) -> Face) -> Self {
                Self { $($role: face($name),)* }
            }
        }
    };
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
