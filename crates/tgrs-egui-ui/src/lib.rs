//! The egui GUI's design system: tokens, icons, atoms and molecules from plain values, with
//! no domain logic.

pub mod atoms;
pub mod icons;
pub mod molecules;
pub mod tokens;

// Only for the formats it makes egui_extras decode
use image as _;
