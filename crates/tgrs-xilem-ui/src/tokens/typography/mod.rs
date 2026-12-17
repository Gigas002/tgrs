//! Typography size scale tokens.

/// Typography sizes in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Typography {
    /// Tiny metadata text (timestamps inside bubbles).
    pub micro: f32,
    /// Small metadata text (subtitles, snippets).
    pub small: f32,
    /// Body text (messages, chat titles).
    pub body: f32,
    /// Section / panel header.
    pub heading: f32,
    /// Large title (auth screen).
    pub title: f32,
}

impl Typography {
    /// Derives the type scale from the configured base font size.
    pub fn from_base(base: f32) -> Self {
        let base = base.clamp(10.0, 28.0);
        Self {
            micro: (base - 3.0).max(9.0),
            small: (base - 1.5).max(10.0),
            body: base,
            heading: base + 1.0,
            title: base + 6.0,
        }
    }
}
