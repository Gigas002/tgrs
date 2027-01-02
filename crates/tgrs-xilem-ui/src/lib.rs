//! Design system for `tgrs-xilem`: tokens, SVG icons, class helpers, atoms, and molecules built on Xilem.
//!
//! Never depends on a workspace crate: every view takes plain values.

pub mod arrange;
pub mod atoms;
pub mod bubble;
pub mod classes;
mod coming;
pub mod focus;
pub mod icons;
pub mod molecules;
pub mod pointer_area;
#[cfg(test)]
mod test_support;
pub mod tokens;
