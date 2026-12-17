//! Atomic GPUI components, one component per directory module.

pub mod avatar;
pub mod badge;
pub mod date_pill;
pub mod divider;
pub mod icon;
pub mod selectable_text;
pub mod text_input;

pub use avatar::{avatar_circle, avatar_color, initials_of};
pub use badge::{pill_badge, unread_badge};
pub use date_pill::date_pill;
pub use divider::{h_divider, v_divider};
pub use icon::svg_icon;
pub use selectable_text::{SelectableText, word_bounds_at};
pub use text_input::{InputEvent, TextInput, bind_input_keys};
