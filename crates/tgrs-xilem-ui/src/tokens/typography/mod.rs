//! Font sizes, from the shared design tokens.

/// Font sizes in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typography {
    /// Times and badges.
    pub micro: f32,
    /// Subtitles and snippets.
    pub small: f32,
    /// Messages and names.
    pub body: f32,
    /// Titles of panes and panels.
    pub heading: f32,
    /// The sign-in screen.
    pub title: f32,
}

impl Typography {
    /// Takes every size from `size`, which knows them by token name.
    pub fn new(size: impl Fn(&str) -> f32) -> Self {
        Self {
            micro: size("text.micro"),
            small: size("text.small"),
            body: size("text.body"),
            heading: size("text.heading"),
            title: size("text.title"),
        }
    }
}
