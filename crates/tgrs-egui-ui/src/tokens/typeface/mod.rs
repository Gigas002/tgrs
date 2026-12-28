//! The font of each element, from the theme.

use std::cell::RefCell;

use egui::{FontFamily, FontId};

use super::BOLD;

#[cfg(test)]
mod tests;

/// The font of an element.
#[derive(Debug, Clone, PartialEq)]
pub struct Font {
    /// One of [`Fonts::own`](super::Fonts::own); `None` for the app's.
    pub family: Option<String>,
    /// In logical pixels.
    pub size: f32,
    /// Bold text.
    pub bold: bool,
}

/// What egui calls the font of `family`, bold or not.
pub(super) fn family_name(family: &str, bold: bool) -> FontFamily {
    let weight = if bold { "bold" } else { "regular" };
    FontFamily::Name(format!("{family} {weight}").into())
}

/// The bold font of `font`'s family.
pub fn bold(font: FontId) -> FontId {
    let family = match &font.family {
        FontFamily::Proportional => FontFamily::Name(BOLD.into()),
        FontFamily::Name(name) => match name.strip_suffix(" regular") {
            Some(family) => family_name(family, true),
            None => font.family,
        },
        FontFamily::Monospace => font.family,
    };
    FontId::new(font.size, family)
}

thread_local! {
    /// egui draws on one thread.
    static FACES: RefCell<Option<Faces>> = const { RefCell::new(None) };
}

macro_rules! faces {
    ($($(#[$doc:meta])* $role:ident = $name:literal, $plain:ident;)*) => {
        struct Faces {
            $($role: FontId,)*
        }

        /// The fonts by what they are for.
        pub struct Typeface;

        impl Typeface {
            /// Takes every font from `font`, which knows them by the element's name. Has to
            /// run before anything is drawn, on the same thread, and in a pass that has
            /// their families; what is drawn after another call has its fonts.
            pub fn install(font: impl Fn(&str) -> Font) {
                let id = |name: &str, plain: FontFamily| {
                    let font = font(name);
                    let family = match (&font.family, font.bold) {
                        (Some(family), bold) => family_name(family, bold),
                        (None, true) if plain == FontFamily::Proportional => {
                            FontFamily::Name(BOLD.into())
                        }
                        (None, _) => plain,
                    };
                    FontId::new(font.size, family)
                };
                let faces = Faces { $($role: id($name, FontFamily::$plain),)* };
                FACES.with_borrow_mut(|all| *all = Some(faces));
            }

            $($(#[$doc])* pub fn $role() -> FontId {
                face(|faces| faces.$role.clone())
            })*
        }
    };
}

faces! {
    /// The text of a message.
    message = "message", Proportional;
    /// Who a message is from.
    sender = "sender", Proportional;
    /// Times.
    time = "time", Proportional;
    /// A chat's name in the list.
    chat_name = "chat_name", Proportional;
    /// A chat's last message in the list.
    chat_preview = "chat_preview", Proportional;
    /// The title of a panel.
    panel_title = "panel_title", Proportional;
    /// The line under a panel's title.
    panel_subtitle = "panel_subtitle", Proportional;
    /// A folder's name.
    folder = "folder", Proportional;
    /// Text on buttons and in menus.
    button = "button", Proportional;
    /// What is typed.
    input = "input", Proportional;
    /// Unread counts.
    badge = "badge", Proportional;
    /// Code in messages.
    code = "code", Monospace;
}

fn face(get: impl FnOnce(&Faces) -> FontId) -> FontId {
    FACES.with_borrow(|faces| {
        get(faces
            .as_ref()
            .expect("Typeface::install runs before anything is drawn"))
    })
}
