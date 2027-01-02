use tgrs_core::model::{
    ChatFolderFilter, MediaFile, MediaKind, MessageEntry, TdMessageSender, TextSpan,
};

use super::*;
use crate::{
    bridge::demo::{CHAT_ALICE, CHAT_RUST},
    session::{Action, test_support::Harness},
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
    // The channel in it is muted, and Alice, who wrote as well, isn't
    assert!(archive.muted && !all.muted);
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
        ..ChatList::default()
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
        ..tgrs_core::model::Media::default()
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

#[test]
fn a_small_picture_or_an_icon_stands_for_media() {
    let mut h = Harness::new();
    let chat_list = &mut h.session.config.chat_list;
    (chat_list.media, chat_list.authors) = (Media::Pictures, true);
    let mut chat = h.session.sidebar.chats[1].clone();
    let mut told = |kind: MediaKind, picture: bool, caption: &str| {
        let media = tgrs_core::model::Media {
            kind,
            minithumbnail: picture.then(|| "aGk=".to_owned()),
            ..photo()
        };
        let mut message = MessageEntry::with_media(5, TdMessageSender::User(1), media, 0);
        if !caption.is_empty() {
            let kind = message.content_type().clone();
            let mut lines = message.content().to_vec();
            lines.push(vec![TextSpan::plain(caption)]);
            message.set_parsed_content(lines, kind, None);
        }
        chat.last_message = Some(message);
        let row = h.session.chat_row_vm(&chat, 0, 1);
        (row.author, row.sign, row.lead, row.snippet)
    };
    let picture = |is_round, is_video| {
        SignVm::Pictures(vec![SmallPictureVm {
            base64: "aGk=".to_owned(),
            is_round,
            is_video,
        }])
    };
    let row = |author: &str, sign, lead: &str, snippet: &str| {
        let [author, lead, snippet] = [author, lead, snippet].map(str::to_owned);
        (author, sign, lead, snippet)
    };
    let of_photo = Some(picture(false, false));
    assert_eq!(
        told(MediaKind::Photo, true, ""),
        row("You:", of_photo.clone(), "Photo", "")
    );
    // The picture tells what it is
    assert_eq!(
        told(MediaKind::Photo, true, "the sea"),
        row("You:", of_photo, "", "the sea")
    );
    assert_eq!(
        told(MediaKind::VideoNote, true, "").1,
        Some(picture(true, true))
    );
    // A file without one has an icon
    let file = Some(SignVm::Icon(Icon::File));
    assert_eq!(
        told(MediaKind::Document, false, "the sea"),
        row("You:", file, "sea.jpg,", "the sea")
    );
    // Others are only told by their name
    assert_eq!(
        told(MediaKind::Voice, false, ""),
        row("", None, "You: Voice message", "")
    );
}

/// As `Media::toGroupPreview` does in Telegram Desktop.
#[test]
fn an_album_is_told_as_a_whole() {
    let mut h = Harness::new();
    let chat_list = &mut h.session.config.chat_list;
    (chat_list.media, chat_list.authors) = (Media::Pictures, true);
    let told = |kinds: &[MediaKind], words: &[(usize, &str)]| {
        let part = |(at, kind): (usize, &MediaKind)| {
            let media = tgrs_core::model::Media {
                kind: *kind,
                minithumbnail: (*kind != MediaKind::Document).then(|| at.to_string()),
                ..photo()
            };
            let mut message =
                MessageEntry::with_media(at as i64 + 1, TdMessageSender::User(1), media, 0);
            if let Some((_, words)) = words.iter().find(|(of, _)| *of == at) {
                let kind = message.content_type().clone();
                let mut lines = message.content().to_vec();
                lines.push(vec![TextSpan::plain(*words)]);
                message.set_parsed_content(lines, kind, None);
            }
            message
        };
        let album: Vec<_> = kinds.iter().enumerate().map(part).collect();
        let told = Session::told_of(&album, "You:".to_owned(), 100);
        let pictures = match told.sign {
            Some(SignVm::Pictures(pictures)) => pictures.len(),
            _ => 0,
        };
        (told.author, pictures, told.lead, told.snippet)
    };
    let row = |author: &str, pictures, lead: &str, snippet: &str| {
        (
            author.to_owned(),
            pictures,
            lead.to_owned(),
            snippet.to_owned(),
        )
    };
    use MediaKind::{Document, Photo, Video};
    assert_eq!(told(&[Photo; 2], &[]), row("You:", 2, "2 photos", ""));
    assert_eq!(told(&[Photo; 5], &[]), row("You:", 3, "5 photos", ""));
    assert_eq!(
        told(&[Photo, Video, Photo], &[]),
        row("You:", 3, "3 media", "")
    );
    assert_eq!(told(&[Document; 2], &[]), row("", 0, "You: 2 files", ""));
    // The words of the only one that has some are those of all
    assert_eq!(
        told(&[Photo; 3], &[(1, "the sea")]),
        row("You:", 3, "", "the sea")
    );
    assert_eq!(
        told(&[Photo; 3], &[(0, "the sea"), (1, "the shore")]),
        row("You:", 3, "3 photos", "")
    );
}

#[test]
fn a_dot_is_at_a_voice_message_nobody_has_played() {
    let mut h = Harness::new();
    let mut chat = h.session.sidebar.chats[1].clone();
    let mut told = |kind: MediaKind, look: Media| {
        h.session.config.chat_list.media = look;
        let media = tgrs_core::model::Media { kind, ..photo() };
        let message = MessageEntry::with_media(5, TdMessageSender::User(2), media, 0);
        chat.last_message = Some(message.with_unheard(true));
        h.session.chat_row_vm(&chat, 0, 1).lead
    };
    assert_eq!(told(MediaKind::Voice, Media::Pictures), "• Voice message");
    assert_eq!(told(MediaKind::Voice, Media::Colored), "Voice message");
    assert_eq!(told(MediaKind::VideoNote, Media::Pictures), "Video message");
}

#[test]
fn the_archive_can_be_a_row_over_the_chats() {
    let mut h = Harness::new();
    assert_eq!(h.session.chat_list_vm().archive, None);
    h.session.config.chat_list.archive = Archive::Row;
    let vm = h.session.chat_list_vm();
    assert_eq!(vm.folders.len(), ChatFolderFilter::ALL.len() - 1);
    let archive = vm.archive.unwrap();
    assert_eq!(
        (archive.chats.as_str(), archive.unread),
        ("Old Releases", 1)
    );
    assert_eq!(archive.unread_names, vec![0..12]);

    h.act(Action::SetChatFilter("a".to_owned()));
    assert_eq!(h.session.chat_list_vm().archive, None);
    h.act(Action::SetChatFilter(String::new()));
    h.act(Action::ToggleArchiveFolder);
    let vm = h.session.chat_list_vm();
    assert_eq!((vm.archive, vm.inside), (None, Some("Archived chats")));
    assert_eq!(vm.chats.len(), 1);
}
