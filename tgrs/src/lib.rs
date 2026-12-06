//! tgrs binary internals, exposed as a library for integration tests.

pub mod app;
pub mod attachment;
pub mod cli;
pub mod config;
pub mod credentials;
pub mod editor;
pub mod file_chooser;
pub mod logger;
pub mod media;
pub mod notifier;
pub mod photo;
pub mod screens;
pub mod settings;
/// The terminal UI: the components, their layout and the terminal.
pub mod ui;
pub mod utils;
pub mod widgets;
