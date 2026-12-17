use std::sync::atomic::Ordering;

use crate::model::ids::*;

#[test]
fn chat_id_none() {
    assert!(ChatId::NONE.is_none());
    assert!(!ChatId::NONE.is_some());
    assert_eq!(ChatId::NONE.as_i64(), 0);
}

#[test]
fn chat_id_some() {
    let id = ChatId::new(123);
    assert!(!id.is_none());
    assert!(id.is_some());
    assert_eq!(id.as_i64(), 123);
}

#[test]
fn message_id_none() {
    assert!(MessageId::NONE.is_none());
    assert!(!MessageId::NONE.is_some());
    assert_eq!(MessageId::NONE.as_i64(), -1);
}

#[test]
fn message_id_some() {
    let id = MessageId::new(456);
    assert!(!id.is_none());
    assert!(id.is_some());
    assert_eq!(id.as_i64(), 456);
}

#[test]
fn atomic_chat_id() {
    let atomic = AtomicChatId::new(ChatId::NONE);
    assert_eq!(atomic.load(Ordering::Relaxed), ChatId::NONE);

    atomic.store(ChatId::new(789), Ordering::Relaxed);
    assert_eq!(atomic.load(Ordering::Relaxed).as_i64(), 789);
}

#[test]
fn atomic_message_id() {
    let atomic = AtomicMessageId::new(MessageId::NONE);
    assert_eq!(atomic.load(Ordering::Relaxed), MessageId::NONE);

    atomic.store(MessageId::new(999), Ordering::Relaxed);
    assert_eq!(atomic.load(Ordering::Relaxed).as_i64(), 999);
}
