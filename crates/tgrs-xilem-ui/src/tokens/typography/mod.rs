//! Font sizes, from the shared design tokens.

macro_rules! typography {
    ($($(#[$doc:meta])* $role:ident = $token:literal,)*) => {
        /// Font sizes in logical pixels.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct Typography {
            $($(#[$doc])* pub $role: f32,)*
        }

        impl Typography {
            /// Takes every size from `size`, which knows them by token name.
            pub fn new(size: impl Fn(&str) -> f32) -> Self {
                Self { $($role: size($token),)* }
            }
        }
    };
}

typography! {
    /// Subtitles and snippets.
    small = "text.small",
    /// Messages and names.
    body = "text.body",
    /// Titles of panes and panels.
    heading = "text.heading",
    /// The sign-in screen.
    title = "text.title",
}
