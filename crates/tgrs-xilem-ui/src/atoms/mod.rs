//! Atomic Xilem views for `tgrs-xilem`, one component per module.

pub mod avatar;
pub mod badge;
pub mod button;
pub mod date_pill;
pub mod divider;
pub mod folder_tab;
pub mod label;
pub mod message_text;
pub mod status_banner;
pub mod text_box;

pub use avatar::avatar;
pub use badge::badge;
pub use button::{chip_button, icon_button, svg_accent_button, svg_icon_button};
pub use date_pill::date_pill;
pub use divider::{h_divider, v_divider};
pub use folder_tab::folder_tab;
pub use label::{heading_label, muted_label};
pub use status_banner::status_banner;
