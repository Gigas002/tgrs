//! 1px horizontal and vertical hairline divider atoms.

use gpui::{Div, div, prelude::*, px};

use crate::tokens::NightPalette;

/// 1px horizontal hairline divider.
pub fn h_divider() -> Div {
    div().w_full().h(px(1.0)).bg(NightPalette::border())
}

/// 1px vertical hairline divider.
pub fn v_divider() -> Div {
    div().w(px(1.0)).h_full().bg(NightPalette::border())
}
