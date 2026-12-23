use tgrs_core::model::ChatKind;

use super::*;

fn chat(id: i64, name: &str, kind: ChatKind, unread: i32) -> ChatListEntry {
    ChatListEntry {
        chat_id: id,
        chat_name: name.to_owned(),
        kind,
        unread_count: unread,
        ..ChatListEntry::default()
    }
}

fn sample() -> Vec<ChatListEntry> {
    vec![
        chat(1, "Alice", ChatKind::Private, 0),
        chat(2, "Rust Group", ChatKind::Group, 3),
        chat(3, "News", ChatKind::Channel, 0),
    ]
}

fn ids(chats: &[ChatListEntry]) -> Vec<i64> {
    chats.iter().map(|c| c.chat_id).collect()
}

#[test]
fn filter_by_folder_and_text() {
    assert_eq!(
        ids(&filter_chats(sample(), ChatFolderFilter::All, "")),
        [1, 2, 3]
    );
    assert_eq!(
        ids(&filter_chats(sample(), ChatFolderFilter::Unread, "")),
        [2]
    );
    assert_eq!(
        ids(&filter_chats(sample(), ChatFolderFilter::All, "  rUsT ")),
        [2]
    );
    // Fuzzily: the letters in order are enough
    assert_eq!(
        ids(&filter_chats(sample(), ChatFolderFilter::All, "rst")),
        [2]
    );
    assert_eq!(
        ids(&filter_chats(sample(), ChatFolderFilter::Channels, "alice")),
        [0; 0]
    );
}

#[test]
fn archive_keeps_everything_it_is_given() {
    assert_eq!(
        ids(&filter_chats(sample(), ChatFolderFilter::Archived, "")),
        [1, 2, 3]
    );
}

#[test]
fn folders_wrap_around() {
    let mut s = SidebarState::default();
    assert_eq!(s.stepped_folder(-1), ChatFolderFilter::Archived);
    s.folder = ChatFolderFilter::Archived;
    assert_eq!(s.stepped_folder(1), ChatFolderFilter::All);
}

#[test]
fn chat_steps_clamp_and_start_at_the_top() {
    let mut s = SidebarState::default();
    assert_eq!(s.stepped_chat(1, 1), None);
    s.refresh(sample());
    assert_eq!(s.stepped_chat(0, 1), Some(1));
    assert_eq!(s.stepped_chat(1, 1), Some(2));
    assert_eq!(s.stepped_chat(3, 1), None);
    assert_eq!(s.stepped_chat(2, -5), Some(1));
}
