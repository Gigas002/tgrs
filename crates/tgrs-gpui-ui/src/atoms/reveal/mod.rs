//! Something that is seen only while the pointer is over what it is in.

use gpui::{Div, prelude::*};

/// The name of the areas.
const GROUP: &str = "reveals";

/// `area`, in which the pointer shows what is [`hidden`].
pub fn reveals(area: Div) -> Div {
    area.group(GROUP)
}

/// `inside` that takes its room, and is seen while the pointer is over the nearest area around it
/// that [`reveals`] it.
pub fn hidden(inside: Div) -> Div {
    inside
        .opacity(0.0)
        .group_hover(GROUP, |inside| inside.opacity(1.0))
}
