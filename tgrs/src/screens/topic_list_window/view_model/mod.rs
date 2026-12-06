//! What the topics pane shows, from its state: a row for each.

use super::TopicListWindow;
use crate::widgets::list_row::{self, PaneProps};

/// What `list` shows.
pub fn build(list: &TopicListWindow) -> PaneProps {
    let store = list.app_context.store();
    let today = list.app_context.today();
    let open = list.app_context.store().open_topic_id();
    PaneProps {
        title: "Topics".to_owned(),
        focused: list.focused,
        empty: Some("Loading topics…".to_owned()),
        rows: list
            .visible_topics
            .iter()
            .map(|topic| list_row::topic_props(topic, store, today, open == Some(topic.topic_id)))
            .collect(),
    }
}

#[cfg(test)]
mod tests;
