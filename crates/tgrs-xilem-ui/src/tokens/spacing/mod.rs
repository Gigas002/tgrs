//! Spacing and corner-radius scale tokens.

/// Spacing scale in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spacing {
    /// Extra-small gap.
    pub xs: f64,
    /// Small gap.
    pub sm: f64,
    /// Medium gap / standard padding.
    pub md: f64,
    /// Large gap / section padding.
    pub lg: f64,
    /// Corner radius for message bubbles (Telegram uses 12px).
    pub radius: f64,
    /// Corner radius for pills & search bar.
    pub pill_radius: f64,
}

impl Spacing {
    /// Standard spacing or denser compact spacing.
    pub const fn new(compact: bool) -> Self {
        if compact {
            Self {
                xs: 2.0,
                sm: 4.0,
                md: 8.0,
                lg: 12.0,
                radius: 10.0,
                pill_radius: 14.0,
            }
        } else {
            Self {
                xs: 4.0,
                sm: 8.0,
                md: 12.0,
                lg: 16.0,
                radius: 12.0,
                pill_radius: 18.0,
            }
        }
    }
}
