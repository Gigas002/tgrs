use tgrs_app::bridge::BackendCommand;
use tgrs_core::model::{
    Media, MediaFile, MediaKind, MessageContentType, MessageEntry, TdMessageSender, TextSpan,
};

use crate::app::test_support::DemoApp;

/// A picture of 1000×600 pixels that `sender` sent with this `caption`, if it isn't empty.
fn picture(id: i64, kind: MediaKind, sender: i64, caption: &str) -> MessageEntry {
    let media = Media {
        kind,
        file: MediaFile {
            id: id as i32,
            local_path: String::new(),
            is_downloaded: false,
            size: 2048,
        },
        file_name: String::new(),
        mime_type: String::new(),
        duration_secs: 72,
        width: 1000,
        height: 600,
        preview: None,
        thumbnail: None,
        minithumbnail: Some("aGk=".to_owned()),
        ..Media::default()
    };
    let mut content = vec![vec![TextSpan::plain(media.summary())]];
    if !caption.is_empty() {
        content.push(vec![TextSpan::plain(caption)]);
    }
    let is = MessageContentType::Media(media);
    let sender = TdMessageSender::User(sender);
    let (no_link, no_reply, none) = (None, None, Vec::new());
    MessageEntry::from_parts(
        id,
        sender,
        content,
        is,
        no_link,
        no_reply,
        1_797_314_300,
        false,
        false,
        none,
        true,
    )
}

const ALICE: i64 = 101;
const ME: i64 = 1;
const EDGES: &str = "base = 'tdesktop'";

fn keys(app: &DemoApp, key: &str) -> usize {
    let elements = app.runtime.elements().into_iter();
    elements.filter(|e| e.key.as_deref() == Some(key)).count()
}

/// The numbers are those of Telegram Desktop's `Photo` and `chat.style`.
#[test]
fn a_picture_alone_is_all_of_its_bubble() {
    let photo = picture(90, MediaKind::Photo, ALICE, "");
    let mut app = DemoApp::showing(EDGES, vec![photo.clone()]);
    let [x, y, width, height] = app.rect_of("picture-90");
    let [_, top, _, below] = app.rect_of("message90");
    // maxMediaSize wide, beside msgMargin
    assert_eq!((width, height), (430.0, 258.0));
    assert_eq!(x, app.rect_of("header")[0] + 16.0);
    assert_eq!(y + height, top + below - 2.0);
    app.hides("Photo");
    app.sent();
    app.click_at((x + 100.0, y + 100.0));
    let asked = app.sent();
    let opens = |command: &BackendCommand| matches!(command, BackendCommand::OpenMedia { .. });
    assert!(asked.iter().any(opens), "{asked:?}");

    // It was a picture with space around it, and what it is
    let app = DemoApp::showing("", vec![photo]);
    assert_eq!(keys(&app, "picture-90"), 0);
    app.shows(&["📷 Photo"]);
}

#[test]
fn a_caption_stands_under_its_picture_in_a_bubble_as_wide() {
    let caption = "A caption";
    let app = DemoApp::showing(EDGES, vec![picture(90, MediaKind::Photo, ME, caption)]);
    let [x, y, width, height] = app.rect_of("picture-90");
    let [_, top, ..] = app.rect_of("message90");
    let text = app.rect(caption);
    // msgPadding at the side, mediaCaptionSkip over the text
    assert_eq!((text[0], text[1]), (x + 11.0, y + height + 5.0));
    // Nothing of the bubble is seen over it
    assert_eq!(y, top + 6.0);
    let [end, _, wide, _] = app.rect_of("composer");
    assert_eq!(x + width, end + wide - 16.0);
    app.hides("📷 Photo");
}

#[test]
fn a_video_has_a_button_and_its_length_on_it() {
    let app = DemoApp::showing(EDGES, vec![picture(90, MediaKind::Video, ALICE, "")]);
    let [x, y, ..] = app.rect_of("picture-90");
    // msgDateImgDelta and msgDateImgPadding
    let length = app.rect("01:12, 2.0 KB");
    assert_eq!((length[0], length[1]), (x + 4.0 + 8.0, y + 4.0 + 2.0));
}

#[test]
fn an_album_is_as_wide_as_a_picture() {
    let one = |id| picture(id, MediaKind::Photo, ALICE, "").with_media_album_id(Some(5));
    let app = DemoApp::showing(EDGES, vec![one(90), one(91), one(92)]);
    let left = app.rect_of("header")[0] + 16.0;
    let [first, second, third] = [90, 91, 92].map(|id| app.rect_of(&format!("picture-{id}")));
    assert_eq!(first[0], left);
    assert_eq!(first[0] + first[2], left + 430.0);
    assert_eq!(second[0] + second[2] + 4.0, third[0]);
    assert!((third[0] + third[2] - left - 430.0).abs() < 0.01);
    assert_eq!(second[1], first[1] + first[3] + 4.0);
}

/// The numbers are those of `maxStickerSize`, `maxVideoMessageSize` and `Message::drawInfo`.
#[test]
fn stickers_and_round_videos_have_the_time_at_their_corner() {
    let left = 16.0;
    let shown = |kind, sender| {
        let mut app = DemoApp::showing(EDGES, vec![picture(90, kind, sender, "")]);
        let begin = app.rect_of("header")[0];
        let relative = |[x, y, w, h]: [f32; 4]| [x - begin, y, w, h];
        let shown = relative(app.rect_of("picture-90"));
        let elements = app.runtime.elements().into_iter();
        let mut metas = elements.filter(|e| e.key.as_deref() == Some("meta"));
        let time = relative(metas.next_back().unwrap().rect);
        app.sent();
        app.click_at((begin + shown[0] + 100.0, shown[1] + 60.0));
        let opens = |command: &BackendCommand| matches!(command, BackendCommand::OpenMedia(_));
        (shown, time, app.sent().iter().any(opens))
    };
    let bottom = |[_, y, _, height]: [f32; 4]| y + height;
    let right = |[x, _, width, _]: [f32; 4]| x + width;

    let (sticker, time, opens) = shown(MediaKind::Sticker, ALICE);
    assert_eq!((sticker[0], sticker[2], sticker[3]), (left, 224.0, 134.0));
    // msgReplyPadding beside it
    assert_eq!(
        (time[0], bottom(time)),
        (left + 224.0 + 6.0, bottom(sticker))
    );
    assert!(!opens);
    let (sticker, time, _) = shown(MediaKind::Sticker, ME);
    assert_eq!(
        (right(time), bottom(time)),
        (right(sticker), bottom(sticker))
    );

    let (round, time, opens) = shown(MediaKind::VideoNote, ALICE);
    assert_eq!((round[0], round[2], round[3]), (left, 240.0, 240.0));
    // The height of normalFont and twice msgDateImgPadding over it, and msgDateImgDelta higher
    assert_eq!(time[0], left + 240.0 - 18.0 - 16.0);
    assert_eq!(bottom(time), bottom(round) - 4.0);
    assert!(opens);
    let (round, time, _) = shown(MediaKind::VideoNote, ME);
    assert_eq!(
        (right(time), bottom(time)),
        (right(round), bottom(round) - 4.0)
    );

    // A file, as it was
    let app = DemoApp::showing("", vec![picture(90, MediaKind::VideoNote, ALICE, "")]);
    assert_eq!(keys(&app, "picture-90"), 0);
}
