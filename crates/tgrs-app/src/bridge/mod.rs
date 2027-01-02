//! What every frontend asks of Telegram and the desktop, and hears back: the commands and
//! events, the backend that runs them, connecting and signing in, and the offline demo.
//!
//! A frontend with its own event loop starts it on a thread with [`spawn_backend`]; one
//! that runs on Tokio makes a [`Connection`] and a [`Backend`] itself.

pub mod backend;
pub mod connect;
pub mod database;
pub mod demo;
pub mod live;
pub mod outside;
pub mod types;

pub use backend::{Backend, BackendConfig, Changed};
pub use connect::{ConnectError, Connection};
pub use demo::{run_demo_backend, run_demo_backend_with_sounds};
pub use live::{BackendThread, Ended, RunningBackend, run_logout, serve, spawn_backend};
pub use outside::OwnFiles;
pub use types::{
    AuthAnswer, AuthPrompt, BackendCommand, BackendEvent, OwnFile, Panel, ReportRequest,
};
