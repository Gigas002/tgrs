use tgrs_core::model::{
    ChatFolderFilter, MediaFile, MediaKind, MessageEntry, TdMessageSender, TextSpan,
};

use super::*;
use crate::{
    bridge::demo::{CHAT_ALICE, CHAT_RUST},
    session::test_support::Harness,
};

#[test]
fn folders_count_unread_chats_and_mark_the_active_one() {
    let h = Harness::new();
    let vm = h.session.chat_list_vm();
    assert_eq!(vm.folders.len(), ChatFolderFilter::ALL.len());
    let all = &vm.folders[0];
    assert!(all.active && all.unread == 2 && all.icon == tgrs_assets::Icon::FolderAll);
    let archive = vm.folders.last().unwrap();
    assert_eq!((archive.label, archive.unread), ("Archive", 1));
}

#[test]
fn rows_show_the_open_chat_and_last_message() {
    let h = Harness::new();
    let vm = h.session.chat_list_vm();
    let alice = &vm.chats[0];
    assert_eq!(alice.chat_id, CHAT_ALICE);
    assert!(alice.selected && alice.pinned && !alice.has_draft);
    assert_eq!(alice.initials, "A");
    assert!(alice.snippet.contains("日本語"));
    assert_eq!(vm.chats[1].chat_id, CHAT_RUST);
    assert!(!vm.chats[1].selected);
}

#[test]
fn a_theme_has_who_wrote_the_last_message_and_what_kind_of_chat_it_is() {
    let mut h = Harness::new();
    let told = |h: &Harness, at: usize| {
        let row = h.session.chat_list_vm().chats.swap_remove(at);
        (row.kind, row.lead, row.snippet)
    };
    let (kind, lead, snippet) = told(&h, 1);
    assert_eq!((kind, lead.as_str()), (None, ""));
    assert_eq!(snippet.chars().count(), 32);

    h.session.config.chat_list = ChatList {
        kinds: true,
        authors: true,
        media: Media::Colored,
        snippet: 200,
    };
    let (kind, lead, snippet) = told(&h, 1);
    assert_eq!((kind, lead.as_str()), (Some(Icon::FolderGroups), "You:"));
    assert!(snippet.ends_with("Xilem, and GPUI."), "{snippet}");
    // Not in a chat with a person
    let (kind, lead, _) = told(&h, 0);
    assert_eq!((kind, lead.as_str()), (None, ""));
}

fn photo() -> tgrs_core::model::Media {
    tgrs_core::model::Media {
        kind: MediaKind::Photo,
        file: MediaFile::default(),
        file_name: "sea.jpg".into(),
        mime_type: "image/jpeg".into(),
        duration_secs: 0,
        width: 800,
        height: 600,
        preview: None,
        thumbnail: None,
        minithumbnail: None,
    }
}

#[test]
fn a_photo_is_told_with_its_caption_after_it() {
    let mut h = Harness::new();
    h.session.config.chat_list.media = Media::Colored;
    let mut chat = h.session.sidebar.chats[1].clone();
    let mut told = |caption: &str| {
        let mut message = MessageEntry::with_media(5, TdMessageSender::User(2), photo(), 0);
        if !caption.is_empty() {
            let kind = message.content_type().clone();
            let mut lines = message.content().to_vec();
            lines.push(vec![TextSpan::plain(caption)]);
            message.set_parsed_content(lines, kind, None);
        }
        chat.last_message = Some(message);
        let row = h.session.chat_row_vm(&chat, 0, 0);
        (row.lead, row.snippet)
    };
    assert_eq!(told(""), ("Photo".to_owned(), String::new()));
    assert_eq!(told("the sea"), ("Photo,".to_owned(), "the sea".to_owned()));
}
