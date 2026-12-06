/// Below this width the layout drops the side panes' details.
pub const SMALL_AREA_WIDTH: u16 = 100;
/// The least height the panes get.
pub const SMALL_AREA_HEIGHT: u16 = 20;
/// The chat list's widest, in percent.
pub const MAX_CHAT_LIST_SIZE: u16 = 50;
/// The chat list's narrowest, in percent.
pub const MIN_CHAT_LIST_SIZE: u16 = 10;
/// The chat list and the topic list together take at most this much of the width, in percent.
pub const MAX_SIDE_PANES_SIZE: u16 = 70;
/// The composer's most rows.
pub const MAX_PROMPT_SIZE: u16 = 20;
/// The composer's fewest rows.
pub const MIN_PROMPT_SIZE: u16 = 3;

pub mod clock;
/// The names the components are known by.
pub mod component_name;
/// What every component does.
pub mod component_traits;
pub mod events;
/// Mouse input on lists.
pub mod mouse;
#[cfg(feature = "media-preview")]
pub mod preview;
/// The terminal: set up, restored, and its events.
pub mod terminal;
pub mod text_input;
mod tui;

pub use tui::Tui;

#[cfg(test)]
pub(crate) mod tests;
