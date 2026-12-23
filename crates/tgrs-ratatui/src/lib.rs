//! tgrs binary internals, exposed as a library for integration tests.

pub mod app;
pub mod cli;
pub mod config;
pub mod editor;
pub mod logger;
pub mod screens;
pub mod settings;
/// The terminal UI: the components, their layout and the terminal.
pub mod ui;
pub mod widgets;

pub use tgrs_app::{attachment, credentials, file_chooser, media, notifier, photo, utils};
