//! A session over the offline demo fixture, for the session's and view models' tests.

use std::{
    collections::HashMap,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use tgrs_client::store::Store;
use tgrs_core::model::MessageEntry;

use super::{Action, Clock, Effects, Session, SessionConfig, timeline::GROUP_GAP_SECS};
use crate::{
    bridge::{
        AuthPrompt, BackendEvent,
        demo::{load_chat_into_store, seed_store},
    },
    settings::Media as MediaSettings,
};

/// A clock that stands still unless it is told that time passes.
pub(crate) struct ManualClock {
    /// Seconds since the Unix epoch when it started.
    unix: i64,
    started: Instant,
    passed: Mutex<Duration>,
}

impl ManualClock {
    fn at(unix: i64) -> Self {
        Self {
            unix,
            started: Instant::now(),
            passed: Mutex::default(),
        }
    }
}

impl Clock for ManualClock {
    fn now_unix(&self) -> i64 {
        self.unix + self.passed.lock().unwrap().as_secs() as i64
    }

    fn now_instant(&self) -> Instant {
        self.started + *self.passed.lock().unwrap()
    }
}

/// A signed-in session over the offline demo fixture.
pub(crate) struct Harness {
    pub(crate) session: Session,
    clock: Arc<ManualClock>,
    history: HashMap<i64, Vec<MessageEntry>>,
}

impl Harness {
    /// A signed-in session over the demo fixture with Alice's chat loaded.
    pub(crate) fn new() -> Self {
        let store = Arc::new(Store::default());
        let history = seed_store(&store);
        let config = SessionConfig {
            no_pictures: false,
            low_memory: false,
            unread_in_title: true,
            media_max_width: 340.0,
            status_time: Some(Duration::from_secs(5)),
            group_gap: GROUP_GAP_SECS,
            send_with_ctrl_enter: false,
            media: MediaSettings {
                auto_download_previews: true,
                ..MediaSettings::default()
            },
            ..SessionConfig::default()
        };
        let clock = Arc::new(ManualClock::at(1_797_314_400));
        let mut session = Session::new(store, config, Arc::clone(&clock) as Arc<dyn Clock>);
        session.update(Action::Backend(BackendEvent::AuthPrompt(AuthPrompt::Ready)));
        session.update(Action::Backend(BackendEvent::StoreUpdated {
            sidebar: true,
            timeline: true,
        }));
        Self {
            session,
            clock,
            history,
        }
    }

    pub(crate) fn act(&mut self, action: Action) -> Effects {
        self.session.update(action)
    }

    /// Lets `time` pass while nobody looks.
    pub(crate) fn passes(&mut self, time: Duration) {
        *self.clock.passed.lock().unwrap() += time;
    }

    /// Lets `time` pass, and what should happen meanwhile happen.
    pub(crate) fn wait(&mut self, time: Duration) {
        self.passes(time);
        if self.session.next_change() == Some(Duration::ZERO) {
            self.act(Action::TimePassed);
        }
    }

    /// What the demo backend does for `OpenChat`.
    pub(crate) fn backend_opens(&mut self, chat_id: i64) -> Effects {
        let store = &self.session.store;
        store.open_chat(chat_id);
        load_chat_into_store(store, chat_id, &self.history);
        self.act(Action::Backend(BackendEvent::StoreUpdated {
            sidebar: true,
            timeline: true,
        }))
    }
}
