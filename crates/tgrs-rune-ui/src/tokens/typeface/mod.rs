//! The font of each element, from the theme.

use std::cell::{Cell, RefCell};

use rune::{Family, tok::TextStyle};

use super::Size;

#[cfg(test)]
mod tests;

/// The font of an element.
#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    /// Its family; `None` for the app's.
    pub family: Option<String>,
    /// In logical pixels.
    pub size: f32,
    /// Bold text.
    pub bold: bool,
}

/// How heavy bold text is.
const BOLD: f32 = 600.0;

/// `style`, bold.
pub const fn bold(style: TextStyle) -> TextStyle {
    TextStyle {
        weight: BOLD,
        ..style
    }
}

thread_local! {
    /// Rune builds what it draws on one thread.
    static FACES: Cell<Option<Faces>> = const { Cell::new(None) };
    /// The names of families: Rune wants them for as long as the program runs.
    static NAMES: RefCell<Vec<&'static str>> = const { RefCell::new(Vec::new()) };
}

/// `name`, kept once however often it is asked for.
fn kept(name: String) -> &'static str {
    NAMES.with_borrow_mut(|names| {
        if let Some(kept) = names.iter().find(|kept| **kept == name) {
            return *kept;
        }
        let kept: &'static str = name.leak();
        names.push(kept);
        kept
    })
}

macro_rules! faces {
    ($($(#[$doc:meta])* $role:ident = $name:literal, $plain:ident;)*) => {
        #[derive(Clone, Copy)]
        struct Faces {
            $($role: TextStyle,)*
        }

        /// The fonts by what they are for.
        pub struct Typeface;

        impl Typeface {
            /// Takes every font from `font`, which knows them by the element's name. Has to
            /// run before anything is drawn, on the same thread; what is drawn after
            /// another call has its fonts.
            pub fn install(font: impl Fn(&str) -> Font) {
                let style = |name: &str, plain: Family| {
                    let font = font(name);
                    // Rune takes a list of names: a comma in one would end it
                    let own = font.family.filter(|family| !family.contains(','));
                    let style = TextStyle {
                        family: own.map_or(plain, |family| Family::Named(kept(family))),
                        ..TextStyle::new(font.size, 400.0)
                    };
                    if font.bold { bold(style) } else { style }
                };
                FACES.set(Some(Faces { $($role: style($name, Family::$plain),)* }));
            }

            $($(#[$doc])* pub fn $role() -> TextStyle {
                faces().$role
            })*
        }
    };
}

faces! {
    /// The text of a message.
    message = "message", Sans;
    /// Who a message is from.
    sender = "sender", Sans;
    /// Times.
    time = "time", Sans;
    /// A chat's name in the list.
    chat_name = "chat_name", Sans;
    /// A chat's last message in the list.
    chat_preview = "chat_preview", Sans;
    /// The title of a panel.
    panel_title = "panel_title", Sans;
    /// The line under a panel's title.
    panel_subtitle = "panel_subtitle", Sans;
    /// A folder's name.
    folder = "folder", Sans;
    /// Text on buttons and in menus.
    button = "button", Sans;
    /// What is typed.
    input = "input", Sans;
    /// Unread counts.
    badge = "badge", Sans;
    /// Code in messages.
    code = "code", Mono;
}

/// Telegram Desktop's normal text, which its other sizes are chosen for.
const THEIR_BODY: f32 = 13.0;

impl Typeface {
    /// Text that is `size` high in Telegram Desktop, in lines `line` high: as much larger or
    /// smaller than normal text here as there.
    pub fn scaled(size: f32, line: f32) -> TextStyle {
        let scale = Size::body() / THEIR_BODY;
        TextStyle {
            line_height: line * scale,
            ..TextStyle::new(size * scale, 400.0)
        }
    }
}

fn faces() -> Faces {
    FACES
        .get()
        .expect("Typeface::install runs before anything is drawn")
}
