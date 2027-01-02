use tgrs_app::{bridge::BackendCommand, session::overlay::Overlay};
use tgrs_client::model::{
    ForwardOrigin, Media, MediaFile, MessageContentType, MessageEntry, TdMessageReplyTo,
    TdMessageReplyToMessage, TdMessageSender, TextSpan,
};
use xilem::masonry::kurbo::{Point, Rect};

use super::*;
use crate::test_support::Window;

/// A picture of 1000×600 pixels that `sender` sent with this `caption`, if it isn't empty.
fn picture(kind: MediaKind, sender: i64, caption: &str) -> MessageEntry {
    let media = Media {
        kind,
        file: MediaFile {
            id: 90,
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
        90,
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
/// Where the chat begins with it.
const LEFT: f64 = 300.0;
/// Where the messages end: historyPaddingBottom and msgMargin are over the composer.
const BOTTOM: f64 = 800.0 - 46.0 - 8.0 - 2.0;

/// The numbers are those of Telegram Desktop's `Photo` and `chat.style`.
#[test]
fn a_picture_alone_is_all_of_its_bubble() {
    let photo = picture(MediaKind::Photo, ALICE, "");
    let mut window = Window::showing(EDGES, photo.clone());
    // maxMediaSize wide, beside msgMargin
    let place = window.as_wide_as(430.0).unwrap();
    let left = LEFT + 16.0;
    let whole = Rect::new(left, BOTTOM - 258.0, left + 430.0, BOTTOM);
    assert_eq!(place, whole);
    assert!(window.place("Photo").is_none_or(|at| at.x0 < LEFT));
    window.clicks_at(place.center());
    let asked = window.asked();
    let opens = |command: &BackendCommand| matches!(command, BackendCommand::OpenMedia { .. });
    assert!(asked.iter().any(opens), "{asked:?}");

    // It was a picture with space around it, and what it is
    let window = Window::showing("", photo);
    let mut texts = window.texts().into_iter();
    assert!(texts.any(|(says, at)| says.contains("📷 Photo") && at.x0 > 320.0));
}

#[test]
fn a_caption_stands_under_its_picture_in_a_bubble_as_wide() {
    let window = Window::showing(EDGES, picture(MediaKind::Photo, ME, "A caption"));
    let bubble = window.as_wide_as(430.0).unwrap();
    assert_eq!((bubble.x1, bubble.y1), (1280.0 - 16.0, BOTTOM));
    let mut texts = window.texts().into_iter();
    let (says, text) = texts.rfind(|(says, _)| says.ends_with("caption")).unwrap();
    // msgPadding at the side, mediaCaptionSkip over the text
    let corner = (bubble.x0 + 11.0, bubble.y0 + 258.0 + 5.0);
    assert_eq!(
        (says.as_str(), text.x0, text.y0),
        ("A caption", corner.0, corner.1)
    );
    // The time is at the other side
    assert_eq!(text.x1, bubble.x1 - 11.0);
}

#[test]
fn a_video_has_its_length_on_it() {
    let window = Window::showing(EDGES, picture(MediaKind::Video, ALICE, ""));
    let video = window.as_wide_as(430.0).unwrap();
    // msgDateImgDelta and msgDateImgPadding
    let length = window.place("01:12, 2.0 KB").unwrap();
    assert_eq!(
        (length.x0, length.y0),
        (video.x0 + 4.0 + 8.0, video.y0 + 4.0 + 2.0)
    );
}

/// Regression: the bubble under the pictures was seen between them.
#[test]
fn between_the_pictures_of_an_album_is_the_chat() {
    let one = |id: i64, caption: &str| {
        let picture = picture(MediaKind::Photo, ALICE, caption);
        let content = picture.content().to_vec();
        let is = MessageContentType::Media(picture.media().cloned().unwrap());
        let sender = TdMessageSender::User(ALICE);
        let mut picture = MessageEntry::plain(id, sender, "", 1_797_314_300);
        picture.set_parsed_content(content, is, None);
        picture.with_media_album_id(Some(7))
    };
    let gaps = |caption: &str| {
        let album = vec![one(90, caption), one(91, "")];
        let mut window = Window::showing_all(EDGES, album);
        let place = window.as_wide_as(430.0).unwrap();
        let chat = window.row(Rect::new(
            place.x1 + 10.0,
            place.y0,
            place.x1 + 11.0,
            place.y1,
        ))[0];
        // They are under each other, and its middle is between them
        let row = window.row(place);
        row.iter().filter(|&&pixel| pixel == chat).count()
    };
    assert_eq!(gaps(""), 430);
    // With a text under them they are in a bubble
    assert_eq!(gaps("A caption"), 0);
}

/// The numbers are those of `maxStickerSize`, `maxVideoMessageSize` and `Message::drawInfo`.
#[test]
fn stickers_and_round_videos_have_the_time_at_their_corner() {
    let right = 1280.0 - 16.0;
    // Around the time: 8 at its sides, and 2 under it
    let shown = |kind, sender, wide| {
        let window = Window::showing(EDGES, picture(kind, sender, ""));
        let place = window.as_wide_as(wide).unwrap();
        let texts = window.texts().into_iter();
        let near = |at: &Rect| at.y0 > place.y0 && at.y1 <= place.y1 && at.x0 > place.center().x;
        let times: Vec<_> = texts.filter(|(_, at)| near(at)).collect();
        let [(_, time)] = times.as_slice() else {
            panic!("{times:?}");
        };
        (place, [time.x0 - 8.0, time.y1 + 2.0])
    };
    let left = LEFT + 16.0;
    let (sticker, time) = shown(MediaKind::Sticker, ALICE, 224.0);
    assert_eq!(
        sticker,
        Rect::new(left, BOTTOM - 134.0, left + 224.0, BOTTOM)
    );
    // msgReplyPadding beside it
    assert_eq!(time, [sticker.x1 + 6.0, BOTTOM]);
    let (sticker, time) = shown(MediaKind::Sticker, ME, 224.0);
    assert_eq!((sticker.x1, time[1]), (right, BOTTOM));
    assert!(time[0] < right - 16.0, "{time:?}");

    let (round, time) = shown(MediaKind::VideoNote, ALICE, 240.0);
    assert_eq!(round, Rect::new(left, BOTTOM - 240.0, left + 240.0, BOTTOM));
    // The height of normalFont and twice msgDateImgPadding over it, and msgDateImgDelta higher
    assert_eq!(time, [round.x1 - 18.0 - 16.0, BOTTOM - 4.0]);
    let (round, time) = shown(MediaKind::VideoNote, ME, 240.0);
    assert_eq!((round.x1, time[1]), (right, BOTTOM - 4.0));

    // A file, as it was
    let window = Window::showing("", picture(MediaKind::VideoNote, ALICE, ""));
    assert!(window.as_wide_as(240.0).is_none());
}

/// The numbers are those of `mediaUnreadSize`, `mediaUnreadSkip` and `msgDateImgPadding`.
#[test]
fn a_dot_is_after_the_length_of_a_round_video_nobody_has_played() {
    let round = picture(MediaKind::VideoNote, ALICE, "").with_unheard(true);
    let window = Window::showing(EDGES, round);
    let place = window.as_wide_as(240.0).unwrap();
    let length = window.place("01:12").unwrap();
    let mut dots = window.all_as_wide_as(7.0).into_iter();
    let dot = dots.rfind(|dot| dot.x0 > length.x0).unwrap();
    assert_eq!(length.x0, place.x0 + 4.0 + 8.0);
    assert_eq!(dot.x0, length.x1 + 5.0);
    assert!(dot.y0 > place.y1 - 22.0, "{dot:?}");
}

#[test]
fn the_time_on_a_picture_is_seen_under_the_pointer() {
    // What is drawn where the time is
    let time = |window: &mut Window, place: Rect| {
        let texts = window.texts().into_iter();
        let near = |at: &Rect| at.y0 > place.center().y && at.x0 > place.center().x;
        let mut times = texts.filter(|(_, at)| near(at) && at.y1 <= place.y1);
        let at = times.next_back().unwrap().1;
        window.row(at)
    };
    for (kind, wide) in [(MediaKind::Photo, 430.0), (MediaKind::Sticker, 224.0)] {
        let shown = |theme| Window::showing(theme, picture(kind, ALICE, ""));
        let mut window = shown(EDGES);
        let place = window.as_wide_as(wide).unwrap();
        let without = time(&mut window, place);
        window.points_at(place.center());
        let with = time(&mut window, place);
        assert_ne!(with, without, "{kind:?}");
        // Beside it, in the same row
        window.points_at(Point::new(place.x1 + 200.0, place.center().y));
        assert_eq!(time(&mut window, place), without, "{kind:?}");

        let mut window = shown("base = 'tdesktop'\n[chat]\npicture_time = 'always'");
        assert_eq!(time(&mut window, place), with, "{kind:?}");
    }
}

/// The numbers are those of `maxAnimatedEmojiSize`, `largeEmojiSize`, its outline and its skip.
#[test]
fn a_few_emoji_are_large() {
    let shown = |text: &str, sender, wide| {
        let sender = TdMessageSender::User(sender);
        let message = MessageEntry::plain(90, sender, text, 1_797_314_300);
        Window::showing(EDGES, message).as_wide_as(wide)
    };
    let left = LEFT + 16.0;
    let one = shown("❤\u{fe0f}", ALICE, 112.0);
    let place = Rect::new(left, BOTTOM - 112.0, left + 112.0, BOTTOM);
    assert_eq!(one, Some(place));
    let two = shown("👍🎉", ALICE, 78.0);
    let place = Rect::new(left, BOTTOM - 38.0, left + 78.0, BOTTOM);
    assert_eq!(two, Some(place));
    // The time is under one's own, msgDateImgDelta lower
    let right = 1280.0 - 16.0;
    let own = shown("👍🎉😂", ME, 118.0);
    let place = Rect::new(right - 118.0, BOTTOM - 64.0, right, BOTTOM);
    assert_eq!(own, Some(place));
}

/// A white half, and one that isn't there.
#[cfg(feature = "media-preview")]
const HALF: &str = "iVBORw0KGgoAAAANSUhEUgAAAAIAAAABCAYAAAD0In+KAAAAEUlEQVR42mP4////fwYGBgYAGe8D/ev96TUAAAAA\
                    SUVORK5CYII=";

#[cfg(feature = "media-preview")]
#[test]
fn a_selected_sticker_is_colored_where_there_is_something_of_it() {
    let sticker = Media {
        kind: MediaKind::Sticker,
        width: 1000,
        height: 500,
        minithumbnail: Some(HALF.to_owned()),
        ..Media::default()
    };
    let sender = TdMessageSender::User(ALICE);
    let sticker = MessageEntry::with_media(90, sender, sticker, 1_797_314_300);
    let mut window = Window::showing(EDGES, sticker);
    let place = window.as_wide_as(224.0).unwrap();
    // Away from the middle, where one goes over into the other
    let (x0, x1, y) = (place.x0, place.x1, place.center().y);
    let halves = [(x0 + 4.0, x0 + 40.0), (x1 - 40.0, x1 - 4.0)];
    let halves = halves.map(|(x0, x1)| Rect::new(x0, y, x1, y));
    let [white, nothing] = halves.map(|half| window.row(half));
    window.act(Action::ToggleSelect(90));
    let [colored, still_nothing] = halves.map(|half| window.row(half));
    assert!(white.iter().all(|&green| green > 250), "{white:?}");
    // Half of #3585d4 over it
    let half = |green: &u8| green.abs_diff(u8::midpoint(255, 0x85)) < 4;
    assert!(colored.iter().all(half), "{colored:?}");
    assert_eq!(still_nothing, nothing);
}

/// The numbers are those of `UnwrappedMedia::drawSurrounding`.
#[test]
fn a_reply_is_beside_what_has_no_bubble() {
    let shown = |sender| {
        let mut message = picture(MediaKind::Sticker, sender, "");
        let to = TdMessageReplyToMessage {
            chat_id: ALICE,
            message_id: 90,
            quote: Some("Hello".to_owned()),
        };
        message.set_reply_to(Some(TdMessageReplyTo::Message(to)));
        let message = message.with_forward_origin(Some(ForwardOrigin::HiddenUser("Ann".into())));
        let window = Window::showing(EDGES, message);
        let [from, words] = ["Ann", "“Hello”"].map(|text| window.place(text).unwrap());
        assert!(from.y1 < words.y0, "{from:?} {words:?}");
        (window.as_wide_as(224.0).unwrap(), from)
    };
    // 6 around the words, and as much between them and the sticker
    let (sticker, from) = shown(ALICE);
    assert_eq!(from.x0, sticker.x1 + 6.0 + 6.0);
    assert_eq!(from.y0, sticker.y0 + 6.0);
    let (sticker, from) = shown(ME);
    assert!(from.x1 < sticker.x0 && from.x0 > LEFT);
}

/// The numbers are those of `historyFastShareSize`, `historyFastShareLeft` and
/// `historyFastShareBottom`.
#[test]
fn a_post_of_a_channel_is_forwarded_by_a_button_beside_it() {
    let post = picture(MediaKind::Photo, ALICE, "");
    let post = post.with_forward_origin(Some(ForwardOrigin::Channel {
        chat_id: 5,
        signature: String::new(),
    }));
    let mut window = Window::showing(EDGES, post.clone());
    let photo = window.as_wide_as(430.0).unwrap();
    let button = window.as_wide_as(31.0).unwrap();
    let corner = Point::new(photo.x1 + 13.0, photo.y1 - 31.0 - 5.0);
    assert_eq!(button, Rect::from_origin_size(corner, (31.0, 31.0)));
    window.clicks_at(button.center());
    let overlay = &window.state.session.overlay;
    assert!(matches!(overlay, Overlay::ForwardPicker { .. }));

    window.theme_is("base = 'tdesktop'\n[chat]\nbeside = []");
    assert_eq!(window.as_wide_as(31.0), None);
}
