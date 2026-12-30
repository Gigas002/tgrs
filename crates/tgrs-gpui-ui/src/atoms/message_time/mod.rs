//! When a message was sent, and whether it was read.

/// The check marks of a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Marks {
    /// Their SVG.
    pub path: &'static str,
    /// There are two of them.
    pub two: bool,
}
