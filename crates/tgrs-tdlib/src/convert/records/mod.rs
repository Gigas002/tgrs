//! Conversions from TDLib records (`Chat`, `User`, `Group`, `File`, `Error`, topics)
//! into backend-neutral [`tgrs_core`] types.

use tdlib_rs::{
    enums::{
        BlockList, ChatMemberStatus, ChatType, MessageSender, MessageTopic, UserStatus, UserType,
    },
    types::{
        BasicGroup, BasicGroupFullInfo, Chat, ChatNotificationSettings, ChatPosition as TdPosition,
        Error as TdError, File as TdFile, ForumTopicInfo, MessageTopicForum, Supergroup,
        SupergroupFullInfo, UpdateForumTopic, User, UserFullInfo,
    },
};
use tgrs_core::model::{
    BasicGroupFullRecord, BasicGroupMemberRecord, BasicGroupRecord, ChatPeerKind, ChatPosition,
    ChatRecord, ClientError, FileProgress, MessageTopicRef, SupergroupFullRecord, SupergroupRecord,
    TopicInfoUpdate, TopicStateUpdate, UserFullRecord, UserKind, UserRecord, UserStatusKind,
};
use tgrs_i18n::t;

use super::{
    draft::draft_text,
    message::{media_file_from_td, message_entry_from_td},
    profile::birthdate_text,
    td_enums::chat_list_from_td,
};

/// Converts a TDLib RPC error into a backend-neutral [`ClientError`].
pub fn client_error_from_td(err: TdError) -> ClientError {
    ClientError::new(err.code, err.message)
}

/// Converts a TDLib [`UserStatus`] into [`UserStatusKind`].
pub fn user_status_from_td(status: &UserStatus) -> UserStatusKind {
    match status {
        UserStatus::Empty => UserStatusKind::Empty,
        UserStatus::Online(o) => UserStatusKind::Online { expires: o.expires },
        UserStatus::Offline(o) => UserStatusKind::Offline {
            was_online: o.was_online,
        },
        UserStatus::Recently(_) => UserStatusKind::Recently,
        UserStatus::LastWeek(_) => UserStatusKind::LastWeek,
        UserStatus::LastMonth(_) => UserStatusKind::LastMonth,
    }
}

/// Converts a TDLib [`User`] into [`UserRecord`].
pub fn user_record_from_td(user: &User) -> UserRecord {
    let (active_usernames, editable_username) = match &user.usernames {
        Some(u) => (u.active_usernames.clone(), u.editable_username.clone()),
        None => (Vec::new(), String::new()),
    };
    let kind = match user.r#type {
        UserType::Regular => UserKind::Regular,
        UserType::Bot(_) => UserKind::Bot,
        UserType::Deleted => UserKind::Deleted,
        UserType::Unknown => UserKind::Unknown,
    };
    UserRecord {
        id: user.id,
        first_name: user.first_name.clone(),
        last_name: user.last_name.clone(),
        active_usernames,
        editable_username,
        phone_number: user.phone_number.clone(),
        status: user_status_from_td(&user.status),
        kind,
        photo: user
            .profile_photo
            .as_ref()
            .map(|p| media_file_from_td(&p.small)),
    }
}

/// Converts a TDLib [`UserFullInfo`] into [`UserFullRecord`].
pub fn user_full_record_from_td(info: &UserFullInfo) -> UserFullRecord {
    UserFullRecord {
        bio: info
            .bio
            .as_ref()
            .map(|b| b.text.clone())
            .unwrap_or_default(),
        bot_description: info
            .bot_info
            .as_ref()
            .map(|b| b.description.clone())
            .unwrap_or_default(),
        birthdate: info.birthdate.as_ref().map(birthdate_text),
    }
}

/// Converts a TDLib [`TdPosition`] into [`ChatPosition`].
pub fn chat_position_from_td(pos: &TdPosition) -> ChatPosition {
    ChatPosition {
        list: chat_list_from_td(pos.list.clone()),
        order: pos.order,
        is_pinned: pos.is_pinned,
    }
}

/// Whether TDLib chat notification settings mute the chat.
pub fn is_chat_muted(settings: &ChatNotificationSettings) -> bool {
    !settings.use_default_mute_for && settings.mute_for > 0
}

/// Converts a TDLib [`Chat`] into [`ChatRecord`].
pub fn chat_record_from_td(chat: &Chat) -> ChatRecord {
    let peer = match &chat.r#type {
        ChatType::Private(p) => ChatPeerKind::Private { user_id: p.user_id },
        ChatType::Secret(s) => ChatPeerKind::Secret {
            secret_chat_id: s.secret_chat_id,
            user_id: s.user_id,
        },
        ChatType::BasicGroup(g) => ChatPeerKind::BasicGroup {
            group_id: g.basic_group_id,
        },
        ChatType::Supergroup(g) => ChatPeerKind::Supergroup {
            group_id: g.supergroup_id,
            is_channel: g.is_channel,
        },
    };
    ChatRecord {
        id: chat.id,
        title: chat.title.clone(),
        peer,
        photo: chat.photo.as_ref().map(|p| media_file_from_td(&p.small)),
        last_message: chat.last_message.as_ref().map(message_entry_from_td),
        positions: chat.positions.iter().map(chat_position_from_td).collect(),
        last_read_inbox_message_id: chat.last_read_inbox_message_id,
        last_read_outbox_message_id: chat.last_read_outbox_message_id,
        unread_count: chat.unread_count,
        unread_mention_count: chat.unread_mention_count,
        unread_reaction_count: chat.unread_reaction_count,
        is_marked_as_unread: chat.is_marked_as_unread,
        is_muted: is_chat_muted(&chat.notification_settings),
        is_blocked: chat.block_list == Some(BlockList::Main),
        can_be_deleted_only_for_self: chat.can_be_deleted_only_for_self,
        can_be_deleted_for_all_users: chat.can_be_deleted_for_all_users,
        draft: draft_text(chat.draft_message.as_ref()),
    }
}

/// Converts a TDLib [`BasicGroup`] into [`BasicGroupRecord`].
pub fn basic_group_record_from_td(group: &BasicGroup) -> BasicGroupRecord {
    BasicGroupRecord {
        id: group.id,
        member_count: group.member_count,
    }
}

/// Converts a TDLib [`BasicGroupFullInfo`] into [`BasicGroupFullRecord`].
pub fn basic_group_full_record_from_td(info: &BasicGroupFullInfo) -> BasicGroupFullRecord {
    let members = info
        .members
        .iter()
        .filter_map(|m| {
            let user_id = match m.member_id {
                MessageSender::User(ref u) => u.user_id,
                _ => return None,
            };
            let role = match m.status {
                ChatMemberStatus::Creator(_) => Some(t!("store-owner").to_owned()),
                ChatMemberStatus::Administrator(_) => Some(t!("store-admin").to_owned()),
                _ => None,
            };
            Some(BasicGroupMemberRecord { user_id, role })
        })
        .collect();
    BasicGroupFullRecord {
        description: info.description.clone(),
        members,
    }
}

/// Converts a TDLib [`Supergroup`] into [`SupergroupRecord`].
pub fn supergroup_record_from_td(group: &Supergroup) -> SupergroupRecord {
    SupergroupRecord {
        id: group.id,
        active_usernames: group
            .usernames
            .as_ref()
            .map(|u| u.active_usernames.clone())
            .unwrap_or_default(),
        member_count: group.member_count,
        is_forum: group.is_forum,
        is_channel: group.is_channel,
    }
}

/// Converts a TDLib [`SupergroupFullInfo`] into [`SupergroupFullRecord`].
pub fn supergroup_full_record_from_td(info: &SupergroupFullInfo) -> SupergroupFullRecord {
    SupergroupFullRecord {
        description: info.description.clone(),
        member_count: info.member_count,
    }
}

/// Converts a TDLib [`TdFile`] into [`FileProgress`].
pub fn file_progress_from_td(file: &TdFile) -> FileProgress {
    FileProgress {
        file_id: file.id,
        downloaded_size: file.local.downloaded_size,
        size: file.size,
        expected_size: file.expected_size,
        local_path: file.local.path.clone(),
        is_downloading_completed: file.local.is_downloading_completed,
    }
}

/// Converts a TDLib [`MessageTopic`] into [`MessageTopicRef`].
pub fn message_topic_from_td(topic: &MessageTopic) -> Option<MessageTopicRef> {
    match topic {
        MessageTopic::Forum(f) => Some(MessageTopicRef::Forum(f.forum_topic_id)),
        _ => None,
    }
}

/// Converts a [`MessageTopicRef`] into TDLib [`MessageTopic`].
pub fn message_topic_to_td(topic: MessageTopicRef) -> MessageTopic {
    match topic {
        MessageTopicRef::Forum(forum_topic_id) => {
            MessageTopic::Forum(MessageTopicForum { forum_topic_id })
        }
    }
}

/// Converts a TDLib [`ForumTopicInfo`] into [`TopicInfoUpdate`].
pub fn topic_info_from_td(info: &ForumTopicInfo) -> TopicInfoUpdate {
    TopicInfoUpdate {
        chat_id: info.chat_id,
        topic_id: info.forum_topic_id,
        name: info.name.clone(),
        is_general: info.is_general,
        is_closed: info.is_closed,
        is_hidden: info.is_hidden,
    }
}

/// Converts a TDLib [`UpdateForumTopic`] into [`TopicStateUpdate`].
pub fn topic_state_from_td(update: &UpdateForumTopic) -> TopicStateUpdate {
    TopicStateUpdate {
        chat_id: update.chat_id,
        topic_id: update.forum_topic_id,
        is_pinned: update.is_pinned,
        unread_mention_count: update.unread_mention_count,
        last_read_inbox_message_id: update.last_read_inbox_message_id,
        last_read_outbox_message_id: update.last_read_outbox_message_id,
        is_muted: is_chat_muted(&update.notification_settings),
        draft: draft_text(update.draft_message.as_ref()),
    }
}

#[cfg(test)]
mod tests;
