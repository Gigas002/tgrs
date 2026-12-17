//! Spacing and corner-radius scale constants for GPUI layouts.

/// Spacing scale in logical pixels.
pub struct Spacing;

impl Spacing {
    /// Extra-small spacing (`4px`).
    pub const XS: f32 = 4.0;
    /// Small spacing (`8px`).
    pub const SM: f32 = 8.0;
    /// Medium spacing (`12px`).
    pub const MD: f32 = 12.0;
    /// Large spacing (`16px`).
    pub const LG: f32 = 16.0;
    /// Standard message bubble corner radius (`12px`).
    pub const BUBBLE_RADIUS: f32 = 12.0;
    /// Tighter corner radius on the grouped/tail side (`4px`).
    pub const BUBBLE_TAIL_RADIUS: f32 = 4.0;
    /// Pill corner radius (`16px`).
    pub const PILL_RADIUS: f32 = 16.0;
}
