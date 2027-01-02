//! Whether the desktop asks programs to move less. Windows is only asked through a function that
//! isn't safe to call, so tgrs doesn't know it there.

/// Tells `listener` nothing: what moves does.
pub async fn follow(_listener: impl FnMut(bool) -> bool) {}
