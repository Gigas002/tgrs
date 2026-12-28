//! Gaps, corners and the sizes of bubbles, from the shared design tokens.

macro_rules! spacing {
    ($($(#[$doc:meta])* $role:ident = $token:literal,)*) => {
        /// Sizes by what they are for, in logical pixels.
        #[derive(Debug, Clone, Copy, PartialEq)]
        pub struct Spacing {
            $($(#[$doc])* pub $role: f64,)*
        }

        impl Spacing {
            /// Takes every size from `size`, which knows them by token name.
            pub fn new(size: impl Fn(&str) -> f32) -> Self {
                Self { $($role: f64::from(size($token)),)* }
            }
        }
    };
}

spacing! {
    /// Between the parts of a control; smaller in the compact mode, as the other gaps.
    xs = "space.xs",
    /// Between related items.
    sm = "space.sm",
    /// Padding of a panel.
    md = "space.md",
    /// Between sections, and at the sides of the messages.
    lg = "space.lg",
    /// Corners of buttons and text boxes.
    radius = "radius.control",
    /// Corners of chips and the search box.
    pill = "radius.pill",
    /// The widest a bubble gets.
    bubble_width = "message.maxWidth",
    /// At the sides of what is in a bubble.
    bubble_x = "message.paddingX",
    /// Over and under what is in a bubble.
    bubble_y = "message.paddingY",
    /// Corners of a bubble.
    bubble_radius = "message.radiusLarge",
    /// The corner of a bubble at who wrote it.
    bubble_tail = "message.radiusSmall",
    /// Width of the picture beside a message.
    message_avatar = "message.avatarSize",
}
