//! Shared headless Tokio session bridge (`live` TDLib backend + offline `demo`
//! backend) used by graphical frontends (`tgrs-xilem` and `tgrs-gpui`).

pub mod demo;
pub mod live;
pub mod types;

pub use demo::run_demo_backend;
pub use live::{run_logout, spawn_backend};
pub use types::{AuthAnswer, AuthPrompt, GuiCommand, GuiEvent, NOTIFICATION_SCOPES};
