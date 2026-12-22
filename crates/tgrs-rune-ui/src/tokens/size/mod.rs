//! The gaps and text sizes, from the shared design tokens.

use std::sync::OnceLock;

static SIZES: OnceLock<Sizes> = OnceLock::new();

macro_rules! sizes {
    ($($(#[$doc:meta])* $role:ident = $token:literal,)*) => {
        struct Sizes {
            $($role: f32,)*
        }

        /// The sizes by what they are for, in logical pixels.
        pub struct Size;

        impl Size {
            /// Takes every size from `size`, which knows them by token name. Has to run
            /// before anything is drawn; only the first call counts.
            pub fn install(size: impl Fn(&str) -> f32) {
                SIZES.get_or_init(|| Sizes { $($role: size($token),)* });
            }

            $($(#[$doc])* pub fn $role() -> f32 {
                sizes().$role
            })*
        }
    };
}

sizes! {
    /// Gap inside a control; smaller in the compact mode, as the other gaps.
    xs = "space.xs",
    /// Gap between related items.
    sm = "space.sm",
    /// Padding of a panel.
    md = "space.md",
    /// Text of times and badges.
    micro = "text.micro",
    /// Text of subtitles and snippets.
    small = "text.small",
    /// Text of messages and names.
    body = "text.body",
    /// Titles of panes and panels.
    heading = "text.heading",
    /// The sign-in screen's title.
    title = "text.title",
}

fn sizes() -> &'static Sizes {
    SIZES
        .get()
        .expect("Size::install runs before anything is drawn")
}
