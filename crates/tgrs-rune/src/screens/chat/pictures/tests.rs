use tgrs_app::{bridge::BackendCommand, session::overlay::Overlay};
use tgrs_core::model::{
    ForwardOrigin, Media, MediaFile, MediaKind, MessageContentType, MessageEntry, TdMessageReplyTo,
    TdMessageReplyToMessage, TdMessageSender, TextSpan,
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

/// Beside each other as in Telegram Desktop, or in rows as `[chat] albums` says.
#[test]
fn an_album_begins_with_a_high_picture_beside_the_others() {
    let one = |id, height| {
        let shown = picture(id, MediaKind::Photo, ALICE, "");
        let content = shown.content().to_vec();
        let mut media = shown.media().cloned().unwrap();
        media.height = height;
        let is = MessageContentType::Media(media);
        let sender = TdMessageSender::User(ALICE);
        let mut shown = MessageEntry::plain(id, sender, "", 1_797_314_300);
        shown.set_parsed_content(content, is, None);
        shown.with_media_album_id(Some(5))
    };
    let shown = |theme: &str| {
        let album = vec![one(90, 2000), one(91, 1000), one(92, 1000)];
        let app = DemoApp::showing(theme, album);
        [90, 91, 92].map(|id| app.rect_of(&format!("picture-{id}")))
    };
    let [first, second, third] = shown(EDGES);
    // 213 pixels wide each: historyGroupWidthMax without historyGroupSkip
    assert_eq!((first[2], first[3]), (213.0, 430.0));
    assert_eq!((second[0], second[1]), (first[0] + 217.0, first[1]));
    assert_eq!((third[0], third[1]), (second[0], first[1] + 217.0));
    assert_eq!(third[3], 213.0);
    let rows = shown("base = 'tdesktop'\nchat.albums = 'rows'");
    assert_eq!([rows[1][1], rows[2][1]], [rows[0][1]; 2]);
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

/// The numbers are those of `mediaUnreadSize`, `mediaUnreadSkip` and `msgDateImgPadding`.
#[test]
fn a_dot_is_after_the_length_of_a_round_video_nobody_has_played() {
    let round = picture(90, MediaKind::VideoNote, ALICE, "").with_unheard(true);
    let app = DemoApp::showing(EDGES, vec![round]);
    let [x, y, _, height] = app.rect_of("picture-90");
    let length = app.rect("01:12");
    let dot = app.rect_of("unheard");
    assert_eq!(length[0], x + 4.0 + 8.0);
    assert_eq!((dot[0], dot[2]), (length[0] + length[2] + 5.0, 7.0));
    assert!(dot[1] > y + height - 22.0, "{dot:?}");
}

/// How much of the last message's time is seen.
fn time(app: &DemoApp) -> f32 {
    let elements = app.runtime.elements().into_iter();
    let mut metas = elements.filter(|e| e.key.as_deref() == Some("meta"));
    metas.next_back().unwrap().opacity
}

#[test]
fn the_time_on_a_picture_is_seen_under_the_pointer() {
    for kind in [MediaKind::Photo, MediaKind::Video, MediaKind::Sticker] {
        let shown = |theme| DemoApp::showing(theme, vec![picture(90, kind, ALICE, "")]);
        let mut app = shown(EDGES);
        assert_eq!(time(&app), 0.0, "{kind:?}");
        let [x, y, width, height] = app.rect_of("picture-90");
        app.point_at((x + width / 2.0, y + height / 2.0));
        assert_eq!(time(&app), 1.0, "{kind:?}");
        // Beside it, in the same row
        app.point_at((x + 700.0, y + height / 2.0));
        assert_eq!(time(&app), 0.0, "{kind:?}");

        let app = shown("base = 'tdesktop'\n[chat]\npicture_time = 'always'");
        assert_eq!(time(&app), 1.0, "{kind:?}");
    }
}

/// Another bar was over the chat in between, and Rune kept what the pointer was over after that.
#[test]
fn the_time_of_a_sticker_goes_with_the_pointer_after_a_selection() {
    let sticker = picture(90, MediaKind::Sticker, ALICE, "");
    let mut app = DemoApp::showing(EDGES, vec![sticker]);
    app.right_click("Notice how short");
    app.click("Select");
    app.press("escape");
    let [x, y, width, height] = app.rect_of("picture-90");
    app.point_at((x + width / 2.0, y + height / 2.0));
    assert_eq!(time(&app), 1.0);
    app.point_at((x + 700.0, y + height / 2.0));
    assert_eq!(time(&app), 0.0);
}

/// The numbers are those of `maxAnimatedEmojiSize`, `largeEmojiSize`, its outline and its skip.
#[test]
fn a_few_emoji_are_large() {
    let shown = |text: &str, sender| {
        let sender = TdMessageSender::User(sender);
        let message = MessageEntry::plain(90, sender, text, 1_797_314_300);
        let app = DemoApp::showing(EDGES, vec![message]);
        let begin = app.rect_of("header")[0];
        let [x, y, w, h] = app.rect_of("emoji");
        [x - begin, y, w, h]
    };
    let [x, _, width, height] = shown("❤\u{fe0f}", ALICE);
    assert_eq!((x, width, height), (16.0, 112.0, 112.0));
    let [x, _, width, height] = shown("👍🎉", ALICE);
    assert_eq!((x, width, height), (16.0, 38.0 + 2.0 + 38.0, 38.0));
    // The time is under one's own, msgDateImgDelta lower
    let [_, _, width, height] = shown("👍🎉😂", ME);
    assert_eq!((width, height), (118.0, 38.0 + 4.0 + 22.0));
}

#[test]
fn a_selected_sticker_is_colored_and_not_its_place() {
    let colored = |kind| {
        let mut app = DemoApp::showing(EDGES, vec![picture(90, kind, ALICE, "")]);
        app.has_pictures();
        app.settle();
        assert_eq!(keys(&app, "selected-sticker"), 0);
        let [x, y, ..] = app.rect_of("picture-90");
        app.right_click_at((x + 20.0, y + 20.0));
        app.click("Select");
        keys(&app, "selected-sticker")
    };
    assert_eq!(colored(MediaKind::Sticker), 1);
    assert_eq!(colored(MediaKind::VideoNote), 0);
}

/// The numbers are those of `UnwrappedMedia::drawSurrounding`.
#[test]
fn a_reply_is_beside_what_has_no_bubble() {
    let shown = |sender| {
        let mut message = picture(90, MediaKind::Sticker, sender, "");
        let to = TdMessageReplyToMessage {
            chat_id: ALICE,
            message_id: 90,
            quote: Some("Hello".to_owned()),
        };
        message.set_reply_to(Some(TdMessageReplyTo::Message(to)));
        let message = message.with_forward_origin(Some(ForwardOrigin::HiddenUser("Ann".into())));
        let app = DemoApp::showing(EDGES, vec![message]);
        app.shows(&["Ann", "“Hello”"]);
        let [reply, from] = ["reply", "forwarded"].map(|key| app.rect_of(key));
        // Over each other
        assert_eq!((from[0], from[1] + from[3]), (reply[0], reply[1]));
        (app.rect_of("picture-90"), from)
    };
    let (sticker, panel) = shown(ALICE);
    assert_eq!(panel[0], sticker[0] + sticker[2] + 6.0);
    assert_eq!(panel[1], sticker[1]);
    let (sticker, panel) = shown(ME);
    assert_eq!(panel[0] + panel[2] + 6.0, sticker[0]);
}

/// The numbers are those of `historyFastShareSize`, `historyFastShareLeft` and
/// `historyFastShareBottom`.
#[test]
fn a_post_of_a_channel_is_forwarded_by_a_button_beside_it() {
    let post = |message: MessageEntry| {
        message.with_forward_origin(Some(ForwardOrigin::Channel {
            chat_id: 5,
            signature: String::new(),
        }))
    };
    let photo = post(picture(90, MediaKind::Photo, ALICE, ""));
    let mut app = DemoApp::showing(EDGES, vec![photo.clone()]);
    let [x, y, width, height] = app.rect_of("picture-90");
    let button = app.rect_of("share");
    let [left, top] = [x + width + 13.0, y + height - 31.0 - 5.0];
    assert_eq!(button, [left, top, 31.0, 31.0]);
    app.click_at((left + 15.0, top + 15.0));
    let overlay = &app.runtime.state.session.overlay;
    assert!(matches!(overlay, Overlay::ForwardPicker { .. }));

    // In the middle of what is hardly higher
    let words = MessageEntry::plain(90, TdMessageSender::User(ALICE), "👍", 1_797_314_300);
    let app = DemoApp::showing(
        "base = 'tdesktop'\n[chat]\nbare = 'stickers'",
        vec![post(words)],
    );
    let [_, y, _, height] = app.rect_of("share");
    let [_, top, _, below] = app.rect_of("message90");
    assert_eq!((y, height), (top + below - 2.0 - 5.0 - 31.0, 31.0));

    let app = DemoApp::showing("", vec![photo]);
    assert_eq!(keys(&app, "share"), 0);
}
