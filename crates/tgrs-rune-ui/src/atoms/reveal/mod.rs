//! Something that is seen only while the pointer is over what it is in.

use rune::El;

/// `area`, in which the pointer shows what is [`hidden`].
pub fn reveals(area: El) -> El {
    area.hover_group_pointer()
}

/// `inside` that takes its room, and is seen while the pointer is over the nearest area around it
/// that [`reveals`] it.
pub fn hidden(inside: El) -> El {
    inside.group_opacity(0.0, 1.0)
}
