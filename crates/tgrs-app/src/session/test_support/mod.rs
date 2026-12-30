//! A session over the offline demo fixture, for the session's and view models' tests.

use std::{collections::HashMap, sync::Arc};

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

/// A clock stopped at a fixed time.
pub(crate) struct FixedClock(pub(crate) i64);

impl Clock for FixedClock {
    fn now_unix(&self) -> i64 {
        self.0
    }

    fn now_instant(&self) -> std::time::Instant {
        std::time::Instant::now()
    }
}

/// A signed-in session over the offline demo fixture.
pub(crate) struct Harness {
    pub(crate) session: Session,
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
            group_gap: GROUP_GAP_SECS,
            send_with_ctrl_enter: false,
            media: MediaSettings {
                auto_download_previews: true,
                ..MediaSettings::default()
            },
            ..SessionConfig::default()
        };
        let mut session = Session::new(store, config, Arc::new(FixedClock(1_797_314_400)));
        session.update(Action::Backend(BackendEvent::AuthPrompt(AuthPrompt::Ready)));
        session.update(Action::Backend(BackendEvent::StoreUpdated {
            sidebar: true,
            timeline: true,
        }));
        Self { session, history }
    }

    pub(crate) fn act(&mut self, action: Action) -> Effects {
        self.session.update(action)
    }

    /// What the demo backend does for `OpenChat`.
    pub(crate) fn backend_opens(&mut self, chat_id: i64) -> Effects {
        let store = &self.session.store;
        store.set_open_chat_id_i64(chat_id);
        load_chat_into_store(store, chat_id, &self.history);
        self.act(Action::Backend(BackendEvent::StoreUpdated {
            sidebar: true,
            timeline: true,
        }))
    }
}
