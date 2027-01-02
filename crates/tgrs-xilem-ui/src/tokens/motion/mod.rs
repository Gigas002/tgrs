//! How things move.

/// What moves, and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Motion {
    /// Nothing does: the system asks for that.
    pub still: bool,
    /// The ring that turns while something is waited for grows and shrinks.
    pub breathing_spinner: bool,
    /// Floating notices fade in and out.
    pub fading_notices: bool,
    /// A press makes a wave.
    pub rippling: bool,
}
