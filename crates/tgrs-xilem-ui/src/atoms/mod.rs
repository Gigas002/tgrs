//! Atomic Xilem views for `tgrs-xilem`, one component per module.

pub mod avatar;
pub mod badge;
pub mod button;
pub mod date_pill;
pub mod divider;
pub mod dot;
mod dust;
pub mod frames;
pub mod label;
pub mod laid_out;
pub mod line;
pub mod message_text;
pub mod message_time;
pub mod moving;
pub mod notice;
pub mod picture;
pub mod pointed;
pub mod pressable;
pub mod qr_code;
pub mod reaction;
pub mod scrolled;
pub mod spinner;
pub mod splitter;
pub mod status_banner;
pub mod switch;
pub mod tab;
pub mod text_box;
pub mod unread_bar;

pub use avatar::avatar;
pub use badge::badge;
pub use button::{chip, panel_button, svg_icon_button, text_button};
pub use date_pill::date_pill;
pub use divider::{h_divider, separator, v_divider};
pub use label::{heading_label, muted_label};
pub use status_banner::status_banner;
pub use tab::tab;
