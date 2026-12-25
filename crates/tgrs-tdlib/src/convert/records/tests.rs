use tdlib_rs::{
    enums::{ChatList, MessageTopic, UserStatus},
    types::{ChatPosition, Error as TdError, MessageTopicForum},
};
use tgrs_core::model::{MessageTopicRef, TdChatList, UserStatusKind};

use super::{
    chat_position_from_td, client_error_from_td, message_topic_from_td, message_topic_to_td,
    user_status_from_td,
};

#[test]
fn converts_error_status_position_and_topic() {
    let err = client_error_from_td(TdError {
        code: 400,
        message: "BAD_REQUEST".to_owned(),
    });
    assert_eq!(err.code, 400);
    assert_eq!(err.message, "BAD_REQUEST");

    assert_eq!(
        user_status_from_td(&UserStatus::Empty),
        UserStatusKind::Empty
    );

    let pos = chat_position_from_td(&ChatPosition {
        list: ChatList::Archive,
        order: 99,
        is_pinned: true,
        source: None,
    });
    assert_eq!(pos.list, TdChatList::Archive);
    assert_eq!(pos.order, 99);
    assert!(pos.is_pinned);

    let topic = MessageTopic::Forum(MessageTopicForum { forum_topic_id: 7 });
    let neutral = message_topic_from_td(&topic).unwrap();
    assert_eq!(neutral, MessageTopicRef::Forum(7));
    assert_eq!(message_topic_to_td(neutral), topic);
}
