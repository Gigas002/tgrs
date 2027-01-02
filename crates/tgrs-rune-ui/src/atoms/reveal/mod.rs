//! Something that is seen only while the pointer is over what it is in.

use rune::El;

/// `area`, in which the pointer shows what is [`hidden`].
pub fn reveals(area: El) -> El {
    // Somebody listens: else Rune may keep the group lit after the pointer has left it, once
    // something else of the window was replaced
    area.hover_group_pointer().on_hover_change_any(|_, _| {})
}

/// `inside` that takes its room, and is seen while the pointer is over the nearest area around it
/// that [`reveals`] it.
pub fn hidden(inside: El) -> El {
    inside.group_opacity(0.0, 1.0)
}
