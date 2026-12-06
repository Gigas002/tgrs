//! A scripted [`Events`] for tests, and its own tests.

use std::{collections::VecDeque, sync::Arc, time::Duration};

use super::*;
use crate::ui::clock::{Clock, ManualClock};

/// Events read in order, each after its delay on `clock`; when they run out, every read
/// moves the clock a minute and returns None, so waiting code sees time pass.
pub struct ScriptedEvents {
    clock: Arc<ManualClock>,
    events: VecDeque<(Duration, Event)>,
}

impl ScriptedEvents {
    /// `events`, each after its delay.
    pub fn new(
        clock: Arc<ManualClock>,
        events: impl IntoIterator<Item = (Duration, Event)>,
    ) -> Self {
        Self {
            clock,
            events: events.into_iter().collect(),
        }
    }

    /// How many events are left.
    pub fn left(&self) -> usize {
        self.events.len()
    }
}

impl Events for ScriptedEvents {
    async fn next(&mut self) -> Option<Event> {
        match self.events.pop_front() {
            Some((delay, event)) => {
                self.clock.advance(delay);
                Some(event)
            }
            None => {
                self.clock.advance(Duration::from_secs(60));
                None
            }
        }
    }

    fn try_next(&mut self) -> Option<Event> {
        None
    }
}

#[tokio::test]
async fn scripted_events_come_in_order_and_move_the_clock() {
    let clock = Arc::new(ManualClock::default());
    let start = clock.now();
    let mut events = ScriptedEvents::new(
        Arc::clone(&clock),
        [
            (Duration::from_millis(300), Event::FocusLost),
            (Duration::ZERO, Event::FocusGained),
        ],
    );
    assert_eq!(events.next().await, Some(Event::FocusLost));
    assert_eq!(clock.now() - start, Duration::from_millis(300));
    assert_eq!(events.next().await, Some(Event::FocusGained));
    assert_eq!(events.left(), 0);
    assert_eq!(events.next().await, None);
}
