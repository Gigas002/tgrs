//! Terminal input, as a port: the run loop and the key handling read [`Event`]s from an
//! [`Events`] they are given, so tests script the keys.

use std::future::Future;

use crate::app::event::Event;

/// Where input comes from.
pub trait Events {
    /// The next event, waiting for it; None once input has ended.
    fn next(&mut self) -> impl Future<Output = Option<Event>>;
    /// An event already queued, without waiting.
    fn try_next(&mut self) -> Option<Event>;
}

#[cfg(test)]
pub(crate) mod tests;
