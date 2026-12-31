use tgrs_core::model::{ForwardOrigin, Media, MediaFile, TextSpan, TextStyle};

use super::*;
use crate::{
    session::{Action, MessageOp, Part, test_support::Harness},
    theme::{Theme, chat::Amounts},
};

fn vm(h: &Harness, id: i64) -> MessageVm {
    let msg = h.session.timeline.message(id).unwrap().clone();
    h.session.message_vm(&msg, false, true, true)
}

#[test]
fn outgoing_and_incoming_messages() {
    let h = Harness::new();
    let mine = vm(&h, 2);
    assert!(mine.outgoing && !mine.show_sender && !mine.avatar_column);
    assert!(mine.meta.ends_with('✓'));
    let theirs = vm(&h, 1);
    assert!(!theirs.outgoing && theirs.show_sender && theirs.show_avatar);
    assert_eq!(theirs.read, ReadMark::None);
    assert!(theirs.text.text.starts_with("Hey!"));
    assert!(theirs.text.runs.is_empty());
}

#[test]
fn a_theme_says_how_a_selected_message_is_told() {
    let mut h = Harness::new();
    let told = |h: &Harness, id, look| {
        let vm = vm(h, id);
        let row = vm.has_colored_row(look);
        (row, vm.has_selected_colors(look), vm.check(look))
    };
    assert_eq!(told(&h, 1, Selection::Rows), (false, false, None));
    assert_eq!(told(&h, 1, Selection::Bubbles), (false, false, None));
    h.act(Action::ToggleSelect(1));
    assert_eq!(told(&h, 1, Selection::Rows), (true, false, None));
    assert_eq!(told(&h, 2, Selection::Rows), (false, false, None));
    assert_eq!(told(&h, 1, Selection::Bubbles), (false, true, Some(true)));
    assert_eq!(told(&h, 2, Selection::Bubbles), (false, false, Some(false)));
    // What was jumped to has its row in both
    h.session.timeline.highlighted = Some(2);
    assert_eq!(told(&h, 2, Selection::Bubbles), (true, false, Some(false)));
}

/// Regression: a theme like Telegram Desktop repeated the name of a private chat in it.
#[test]
fn a_theme_leaves_the_name_out_of_private_chats() {
    let mut h = Harness::new();
    let mut theme = Theme::default();
    theme.chat.sender_names = SenderNames::Groups;
    h.session.config = h.session.config.drawing(Part::ALL, &theme);
    let msg = h.session.timeline.message(1).unwrap().clone();
    let named = |is_group| {
        h.session
            .message_vm(&msg, false, true, is_group)
            .show_sender
    };
    assert_eq!((named(false), named(true)), (false, true));
}

#[test]
fn the_time_of_day_shows_however_old_a_message_is() {
    let h = Harness::new();
    let mut old = MessageEntry::plain(1, TdMessageSender::User(2), "hi", 0);
    let clock = tgrs_core::model::time_in_zone(0, &jiff::tz::TimeZone::UTC)
        .strftime("%H:%M")
        .to_string();
    let vm = |h: &Harness, m: &MessageEntry| h.session.message_vm(m, true, false, false);
    let shown = vm(&h, &old);
    assert_eq!(shown.time, clock);
    assert_ne!(shown.meta, clock);
    assert!(shown.grouped && !shown.last_in_group);
    old.set_is_edited(true);
    assert_eq!(vm(&h, &old).time, format!("edited {clock}"));
}

#[test]
fn selection_highlight_and_spoilers_show() {
    let mut h = Harness::new();
    h.act(Action::ToggleSelect(1));
    h.act(Action::JumpTo {
        message_id: 1,
        from: None,
    });
    let v = vm(&h, 1);
    assert!(v.selected && v.highlighted && v.spoiler_revealed);
    h.act(Action::Message(MessageOp::ToggleSpoiler, 1));
    assert!(h.session.timeline.revealed_spoilers.contains(&1));
}

#[test]
fn text_runs_cover_styled_spans() {
    let content = vec![
        vec![
            TextSpan::plain("a "),
            TextSpan::styled(
                "bold",
                TextStyle {
                    bold: true,
                    ..TextStyle::default()
                },
            ),
        ],
        vec![TextSpan::plain("x")],
    ];
    let msg = MessageEntry::from_parts(
        1,
        TdMessageSender::User(1),
        content,
        MessageContentType::Text,
        None,
        None,
        0,
        false,
        false,
        Vec::new(),
        true,
    );
    let t = text_vm(&msg, MediaLook::default());
    assert_eq!(t.text, "a bold\nx");
    assert_eq!(t.runs.len(), 1);
    assert_eq!(&t.text[t.runs[0].range.clone()], "bold");
}

/// Regression: `📷 Photo` stood under each picture, and `🎵 Audio` under the name of each song.
#[test]
fn a_theme_leaves_out_what_a_picture_is() {
    let link = TextSpan {
        style: TextStyle::MENTION,
        target: Some(tgrs_core::model::EntityTarget::Mention("alice".into())),
        ..TextSpan::plain("@alice")
    };
    let of = |kind| {
        let file = MediaFile {
            id: 5,
            local_path: String::new(),
            is_downloaded: false,
            size: 2048,
        };
        let media = Media {
            kind,
            file,
            file_name: String::new(),
            mime_type: String::new(),
            duration_secs: 0,
            width: 800,
            height: 600,
            preview: None,
            thumbnail: None,
            minithumbnail: None,
            ..Media::default()
        };
        let content = vec![vec![TextSpan::plain(media.summary())], vec![link.clone()]];
        let sender = TdMessageSender::User(2);
        let mut message = MessageEntry::plain(7, sender, "", 0);
        message.set_parsed_content(content, MessageContentType::Media(media), None);
        message
    };
    let look = |pictures, files| MediaLook {
        pictures,
        files,
        ..MediaLook::default()
    };
    let usual = MediaLook::default();
    let edges = look(MediaPlace::Edges, Files::Strip);
    let circle = look(MediaPlace::Inside, Files::Circle);
    let says = |kind, look| text_vm(&of(kind), look).text;
    let (photo, song) = (MediaKind::Photo, MediaKind::Audio);
    assert_eq!(says(photo, edges), "@alice");
    assert_eq!(says(photo, usual), "📷 Photo\n@alice");
    assert_eq!(says(photo, circle), "📷 Photo\n@alice");
    assert_eq!(says(song, edges), "🎵 Audio\n@alice");
    assert_eq!(says(song, circle), "@alice");
    // What is clicked on is counted in the same text
    let at = |look, at| body_entity_at_byte(&of(photo), look, at).is_some();
    assert!(at(edges, 0) && !at(usual, 0));
}

#[test]
fn a_theme_draws_a_few_emoji_large() {
    let mut h = Harness::new();
    let mut shown = |bare, text: &str| {
        h.session.config.bare = bare;
        let msg = MessageEntry::plain(1, TdMessageSender::User(2), text, 0);
        let origin = Some(ForwardOrigin::HiddenUser("Ann".to_owned()));
        let msg = msg.with_forward_origin(origin);
        let vm = h.session.message_vm(&msg, false, true, true);
        assert_eq!(
            (vm.bare, vm.forwarded.is_some()),
            (!vm.emoji.is_empty(), true)
        );
        (vm.emoji, vm.text.text)
    };
    let as_text = |text: &str| (Vec::new(), text.to_owned());
    assert_eq!(shown(Bare::Stickers, "👍"), as_text("👍"));
    assert_eq!(shown(Bare::Floating, "👍 ok"), as_text("👍 ok"));
    let two = vec!["👍".to_owned(), "🇯🇵".to_owned()];
    assert_eq!(shown(Bare::Floating, "👍🇯🇵"), (two, String::new()));
}

/// A round video message is a file until there is a picture of it.
#[test]
fn a_theme_makes_video_messages_round() {
    let mut h = Harness::new();
    let mut shown = |bare, has_picture: bool| {
        h.session.config.bare = bare;
        h.session.config.files = Files::Circle;
        let media = Media {
            kind: MediaKind::VideoNote,
            duration_secs: 72,
            file: MediaFile {
                size: 1_300_000,
                ..MediaFile::default()
            },
            minithumbnail: has_picture.then(|| "aGk=".to_owned()),
            ..Media::default()
        };
        let msg = MessageEntry::with_media(1, TdMessageSender::User(2), media, 0);
        let vm = h.session.message_vm(&msg, false, true, true);
        let media = vm.media.unwrap();
        let words = (vm.show_sender, vm.text.text);
        assert_eq!((vm.bare, media.file.is_none()), (media.is_bare, vm.bare));
        (vm.bare, media.length, words)
    };
    let nothing = |has_name| (has_name, String::new());
    assert_eq!(shown(Bare::Stickers, true), (false, None, nothing(true)));
    assert_eq!(shown(Bare::Floating, false), (false, None, nothing(true)));
    let length = Some("1:12".to_owned());
    assert_eq!(shown(Bare::Floating, true), (true, length, nothing(false)));
}

/// A video is a row with a circle only where it isn't a picture from edge to edge.
#[test]
fn a_theme_makes_files_a_circle_with_their_name() {
    let mut h = Harness::new();
    let mut shown = |kind, pictures, files| {
        h.session.config.pictures = pictures;
        h.session.config.files = files;
        let media = Media {
            kind,
            ..Media::default()
        };
        let msg = MessageEntry::with_media(1, TdMessageSender::User(2), media, 0);
        let vm = h.session.message_vm(&msg, false, true, false);
        let media = vm.media.unwrap();
        (media.file.is_some(), media.file_label.is_some())
    };
    let (inside, edges) = (MediaPlace::Inside, MediaPlace::Edges);
    assert_eq!(
        shown(MediaKind::Document, inside, Files::Strip),
        (false, true)
    );
    for kind in [MediaKind::Document, MediaKind::Audio, MediaKind::Voice] {
        assert_eq!(shown(kind, edges, Files::Circle), (true, false));
    }
    assert_eq!(
        shown(MediaKind::Video, inside, Files::Circle),
        (true, false)
    );
    assert_eq!(shown(MediaKind::Video, edges, Files::Circle), (false, true));
    assert_eq!(
        shown(MediaKind::Photo, inside, Files::Circle),
        (false, true)
    );
}

#[test]
fn media_box_fits_and_has_a_floor() {
    let (sw, sh) = media_box(512, 512, true, 340.0);
    assert!(sw <= 180.0 && sh <= 180.0);
    let (pw, ph) = media_box(1920, 1080, false, 340.0);
    assert!(pw <= 340.0 && ph <= 280.0 && pw > ph);
    assert_eq!(media_box(0, 0, false, 340.0), (260.0, 190.0));
    assert_eq!(media_box(10, 1000, false, 340.0).0, 64.0);
    assert_eq!(media_box(1920, 1080, false, 480.0), (480.0, 270.0));
    assert_eq!(media_box(0, 0, false, 120.0).0, 120.0);
}

#[test]
fn inline_entities_code_block_copy_and_expandable_blockquote_work() {
    use crate::bridge::BackendCommand;
    use tgrs_core::model::EntityTarget;

    let mut h = Harness::new();
    let msg = MessageEntry::from_parts(
        99,
        TdMessageSender::User(2),
        vec![vec![
            TextSpan {
                text: "@alice".into(),
                style: TextStyle::MENTION,
                url: None,
                target: Some(EntityTarget::Mention("alice".into())),
                code_language: None,
                quote_expandable: false,
            },
            TextSpan::plain(" "),
            TextSpan {
                text: "#rust".into(),
                style: TextStyle::BOLD,
                url: None,
                target: Some(EntityTarget::Hashtag("#rust".into())),
                code_language: None,
                quote_expandable: false,
            },
            TextSpan::plain(" "),
            TextSpan {
                text: "fn f() {}".into(),
                style: TextStyle::CODE,
                url: None,
                target: None,
                code_language: Some("rust".into()),
                quote_expandable: false,
            },
            TextSpan::plain(" "),
            TextSpan {
                text: "Long collapsible quote text ".repeat(10),
                style: TextStyle::DIM,
                url: None,
                target: None,
                code_language: None,
                quote_expandable: true,
            },
        ]],
        MessageContentType::Text,
        None,
        None,
        1_700_000_000,
        false,
        false,
        Vec::new(),
        true,
    );
    h.session.timeline.messages.push(msg.clone());
    let idx = h.session.timeline.messages.len() - 1;
    h.session.timeline.index.insert(99, idx);

    let v = h.session.message_vm(&msg, false, true, false);
    assert_eq!(v.code_blocks.len(), 1);
    assert_eq!(v.code_blocks[0].language, "rust");
    assert_eq!(v.code_blocks[0].code, "fn f() {}");
    assert!(!v.code_blocks[0].tokens.is_empty());
    assert_eq!(v.blockquotes.len(), 1);
    assert!(!v.blockquotes[0].expanded);

    // Clicking @alice triggers FindUsername("alice")
    h.act(Action::TextPress {
        message_id: 99,
        at: 2,
        clicks: 1,
    });
    let fx = h.session.update(Action::TextRelease);
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::FindUsername(u)] if u == "alice"
    ));

    // Copying code block 0 copies raw code text
    let fx = h.session.update(Action::CopyCodeBlock {
        message_id: 99,
        index: 0,
    });
    assert!(matches!(
        fx.commands.as_slice(),
        [BackendCommand::CopyText(code)] if code == "fn f() {}"
    ));

    // Toggling expandable blockquote switches expanded state
    h.act(Action::ToggleBlockquote {
        message_id: 99,
        index: 0,
    });
    let v2 = h.session.message_vm(&msg, false, true, false);
    assert!(v2.blockquotes[0].expanded);
}

#[test]
fn album_mosaic_partitions_all_items_within_max_width() {
    for count in 2..=10 {
        let dims: Vec<(i32, i32)> = (0..count).map(|i| (800 + i * 50, 600)).collect();
        let rows = album_mosaic(&dims, 340.0);
        let mut seen = Vec::new();
        for row in &rows {
            let row_w: f32 = row.iter().map(|(_, w, _)| *w).sum::<f32>()
                + ALBUM_TILE_GAP * (row.len().saturating_sub(1) as f32);
            assert!(
                row_w <= 344.0,
                "count={count} row width {row_w} exceeded max"
            );
            for &(idx, w, h) in row {
                assert!(w >= 48.0 && h >= 72.0);
                seen.push(idx);
            }
        }
        assert_eq!(seen, (0..count as usize).collect::<Vec<_>>());
    }
}

#[test]
fn incoming_message_vm_resolves_sender_photo_avatar_and_album_tiles() {
    use tgrs_core::model::{UserKind, UserRecord};

    let mut h = Harness::new();
    let avatar_file = MediaFile {
        id: 888,
        local_path: "/tmp/alice-avatar.jpg".into(),
        is_downloaded: true,
        size: 4096,
    };
    h.session.store.users().insert(
        2,
        UserRecord {
            id: 2,
            first_name: "Alice".into(),
            kind: UserKind::Regular,
            photo: Some(avatar_file),
            ..UserRecord::default()
        },
    );
    h.session
        .media
        .ready(888, PathBuf::from("/tmp/alice-avatar.jpg"));

    let make_photo = |id: i64| {
        let media = Media {
            kind: MediaKind::Photo,
            file: MediaFile {
                id: id as i32,
                local_path: String::new(),
                is_downloaded: false,
                size: 2048,
            },
            file_name: format!("pic{id}.jpg"),
            mime_type: "image/jpeg".into(),
            duration_secs: 0,
            width: 800,
            height: 600,
            preview: None,
            thumbnail: None,
            minithumbnail: None,
            ..Media::default()
        };
        MessageEntry::with_media(id, TdMessageSender::User(2), media, 1_797_314_500)
            .with_media_album_id(Some(999))
    };
    let m1 = make_photo(201);
    let m2 = make_photo(202);
    let vm = h
        .session
        .message_vm_with_album(&m1, &[&m1, &m2], false, true, true);
    assert_eq!(
        vm.sender_avatar,
        Some(PathBuf::from("/tmp/alice-avatar.jpg"))
    );
    assert!(vm.media.is_none());
    assert_eq!(vm.album.len(), 1);
    assert_eq!(vm.album[0].len(), 2);
    assert_eq!(vm.album[0][0].message_id, 201);
    assert_eq!(vm.album[0][1].message_id, 202);
}

#[test]
fn an_album_of_files_is_a_row_for_each_with_its_own_text() {
    use super::file::{Beside, rows};

    let mut h = Harness::new();
    let sent = |id: i64, kind: MediaKind, caption: &str| {
        let media = Media {
            kind,
            file_name: format!("{id}.pdf"),
            ..Media::default()
        };
        let mut content = vec![vec![TextSpan::plain(media.summary())]];
        if !caption.is_empty() {
            content.push(vec![TextSpan::plain(caption)]);
        }
        let is = MessageContentType::Media(media);
        let sender = TdMessageSender::User(2);
        let (none, at) = (Vec::new(), 1_797_314_500);
        MessageEntry::from_parts(
            id, sender, content, is, None, None, at, false, false, none, true,
        )
        .with_media_album_id(Some(999))
    };
    let first = sent(201, MediaKind::Document, "");
    let second = sent(202, MediaKind::Document, "What the second is");
    let third = sent(203, MediaKind::Document, "And the third");
    let album = [&first, &second, &third];
    let shown = |h: &Harness, album: &[&MessageEntry]| {
        let session = &h.session;
        // As the timeline does: the first with a text stands for all
        session.message_vm_with_album(album[1], album, false, true, false)
    };

    // They were tiles, and only one had its text
    let vm = shown(&h, &album);
    assert!(vm.files.is_empty() && vm.album.iter().flatten().count() == 3);
    assert!(vm.text.text.ends_with("What the second is"));

    h.session.config.files = Files::Circle;
    let vm = shown(&h, &album);
    assert!(vm.album.is_empty() && vm.media.is_none() && !vm.has_words());
    let texts = vm.files.iter().map(|file| file.text.text.as_str());
    assert!(texts.eq(["", "What the second is", "And the third"]));
    let beside = |others| -> Vec<_> {
        let rows = rows(&vm, others).into_iter();
        rows.map(|row| (row.message.id, row.beside)).collect()
    };
    let words = Beside::Words;
    let found = beside([false, false]);
    assert_eq!(found[0], (201, [Beside::Nothing, Beside::File]));
    assert_eq!(found[1], (202, [Beside::File, words]));
    assert_eq!(found[2], (203, [words, words]));
    assert_eq!(
        beside([true, true])[0],
        (201, [Beside::Other, Beside::File])
    );

    // The time is beside the last, if nothing is under that
    let vm = shown(&h, &[&second, &first]);
    let last = |others| rows(&vm, others).last().unwrap().beside;
    assert_eq!(last([false, false]), [words, Beside::Nothing]);
    assert_eq!(last([false, true]), [words, Beside::Other]);

    // Together with a photo they stay tiles
    let photo = sent(204, MediaKind::Photo, "");
    let vm = shown(&h, &[&first, &photo]);
    assert!(vm.files.is_empty() && !vm.album.is_empty());
}

#[test]
fn code_blocks_and_expandable_blockquotes_are_not_duplicated_in_body_text() {
    use crate::bridge::BackendCommand;
    use tgrs_core::model::EntityTarget;

    let mut h = Harness::new();
    let msg = MessageEntry::from_parts(
        105,
        TdMessageSender::User(2),
        vec![
            vec![TextSpan::plain("Intro")],
            vec![TextSpan {
                text: "fn main() {}".into(),
                style: TextStyle::CODE,
                url: None,
                target: None,
                code_language: Some("rust".into()),
                quote_expandable: false,
            }],
            vec![TextSpan {
                text: "Hidden collapsible quote".into(),
                style: TextStyle::DIM,
                url: None,
                target: None,
                code_language: None,
                quote_expandable: true,
            }],
            vec![TextSpan {
                text: "@alice".into(),
                style: TextStyle::MENTION,
                url: None,
                target: Some(EntityTarget::Mention("alice".into())),
                code_language: None,
                quote_expandable: false,
            }],
        ],
        MessageContentType::Text,
        None,
        None,
        1_700_000_000,
        false,
        false,
        Vec::new(),
        true,
    );
    h.session.timeline.messages.push(msg.clone());
    let idx = h.session.timeline.messages.len() - 1;
    h.session.timeline.index.insert(105, idx);

    let v = h.session.message_vm(&msg, false, true, false);
    assert_eq!(v.code_blocks.len(), 1);
    assert_eq!(v.blockquotes.len(), 1);
    assert!(
        !v.text.text.contains("fn main() {}"),
        "code block should not be duplicated in body text: {:?}",
        v.text.text
    );
    assert!(
        !v.text.text.contains("Hidden collapsible quote"),
        "expandable blockquote should not be duplicated in body text: {:?}",
        v.text.text
    );
    assert!(v.text.text.contains("Intro"), "{:?}", v.text.text);
    let at = v
        .text
        .text
        .find("@alice")
        .expect("@alice present in body text");
    h.act(Action::TextPress {
        message_id: 105,
        at: at + 1,
        clicks: 1,
    });
    let fx = h.session.update(Action::TextRelease);
    assert!(
        matches!(fx.commands.as_slice(), [BackendCommand::FindUsername(u)] if u == "alice"),
        "clicking @alice after extracted blocks must resolve at deduplicated byte offset, got {:?}",
        fx.commands
    );
}

#[test]
fn a_theme_says_how_large_and_long_media_is() {
    let mut h = Harness::new();
    let video = Media {
        kind: MediaKind::Video,
        file: MediaFile {
            size: 1_258_292,
            ..MediaFile::default()
        },
        file_name: "clip.mp4".to_owned(),
        duration_secs: 12,
        ..Media::default()
    };
    let msg = MessageEntry::with_media(1, TdMessageSender::User(2), video, 0);
    let mut says = |amounts| {
        h.session.config.amounts = amounts;
        let media = h.session.message_vm(&msg, false, true, false).media;
        media.map(|media| (media.length, media.file_label)).unwrap()
    };
    let some = |text: &str| Some(text.to_owned());
    assert_eq!(
        says(Amounts::Short),
        (some("0:12, 1.2 MiB"), some("Video · clip.mp4 (1.2 MiB)"))
    );
    assert_eq!(
        says(Amounts::Long),
        (some("00:12, 1.2 MB"), some("Video · clip.mp4 (1.2 MB)"))
    );
}
