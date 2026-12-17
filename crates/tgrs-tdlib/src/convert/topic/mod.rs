//! Conversions for forum topics.

use tdlib_rs::types::{ChatNotificationSettings, ForumTopic, ForumTopicInfo, UpdateForumTopic};
use tgrs_core::model::TopicEntry;

use super::{draft::draft_text, message::message_entry_from_td};

/// Updates the metadata fields of a [`TopicEntry`] from TDLib's [`ForumTopicInfo`].
pub fn apply_topic_info(entry: &mut TopicEntry, info: &ForumTopicInfo) {
    entry.name = info.name.clone();
    entry.is_general = info.is_general;
    entry.is_closed = info.is_closed;
    entry.is_hidden = info.is_hidden;
}

/// Applies a TDLib [`UpdateForumTopic`] to a [`TopicEntry`].
pub fn apply_topic_update(entry: &mut TopicEntry, update: &UpdateForumTopic) {
    entry.is_pinned = update.is_pinned;
    entry.unread_mention_count = update.unread_mention_count;
    entry.last_read_inbox_message_id = update.last_read_inbox_message_id;
    entry.last_read_outbox_message_id = update.last_read_outbox_message_id;
    if entry
        .last_message
        .as_ref()
        .is_some_and(|m| update.last_read_inbox_message_id >= m.id())
    {
        entry.unread_count = 0;
    }
    entry.is_muted = is_muted(&update.notification_settings);
    entry.draft = draft_text(update.draft_message.as_ref());
}

/// Converts a TDLib [`ForumTopic`] into [`TopicEntry`].
pub fn topic_entry_from_td(topic: &ForumTopic) -> TopicEntry {
    let mut entry = TopicEntry {
        chat_id: topic.info.chat_id,
        topic_id: topic.info.forum_topic_id,
        order: topic.order,
        last_message: topic.last_message.as_ref().map(message_entry_from_td),
        is_pinned: topic.is_pinned,
        unread_count: topic.unread_count,
        unread_mention_count: topic.unread_mention_count,
        last_read_inbox_message_id: topic.last_read_inbox_message_id,
        last_read_outbox_message_id: topic.last_read_outbox_message_id,
        is_muted: is_muted(&topic.notification_settings),
        draft: draft_text(topic.draft_message.as_ref()),
        ..TopicEntry::default()
    };
    apply_topic_info(&mut entry, &topic.info);
    entry
}

fn is_muted(settings: &ChatNotificationSettings) -> bool {
    !settings.use_default_mute_for && settings.mute_for > 0
}
