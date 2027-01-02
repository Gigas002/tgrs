//! How things move.

/// What moves, and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Motion {
    /// Nothing does: the system asks for that.
    pub still: bool,
}
