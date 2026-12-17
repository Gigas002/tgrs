//! Typography size scale constants for GPUI layouts.

/// Font sizes in logical pixels.
pub struct Typography;

impl Typography {
    /// Micro text: timestamps, badges (`11px`).
    pub const MICRO: f32 = 11.0;
    /// Small text: snippets, subtitles (`12.5px`).
    pub const SMALL: f32 = 12.5;
    /// Body text: messages, chat titles (`14px`).
    pub const BODY: f32 = 14.0;
    /// Heading text: pane headers, drawer titles (`16px`).
    pub const HEADING: f32 = 16.0;
    /// Title text: auth screen headings (`22px`).
    pub const TITLE: f32 = 22.0;
}
