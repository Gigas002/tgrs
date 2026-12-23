//! Gaps and corner radii, from the shared design tokens.

/// Gaps and corner radii in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    /// Inside a control.
    pub xs: f64,
    /// Between related items.
    pub sm: f64,
    /// Padding of a panel.
    pub md: f64,
    /// Between sections.
    pub lg: f64,
    /// Corners of a bubble.
    pub radius: f64,
    /// Corners of chips, badges and the search box.
    pub pill_radius: f64,
}

impl Spacing {
    /// Takes every size from `size`, which knows them by token name.
    pub fn new(size: impl Fn(&str) -> f32) -> Self {
        let size = |name| f64::from(size(name));
        Self {
            xs: size("space.xs"),
            sm: size("space.sm"),
            md: size("space.md"),
            lg: size("space.lg"),
            radius: size("message.radiusLarge"),
            pill_radius: size("radius.pill"),
        }
    }
}
