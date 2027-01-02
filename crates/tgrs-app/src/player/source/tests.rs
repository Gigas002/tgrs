use std::io::Write as _;

use flate2::Compression;
use flate2::write::GzEncoder;
use image::codecs::gif::GifEncoder;
use image::{Delay, Rgba, RgbaImage};

use super::*;
use crate::player::tests::track;

/// A red bar that goes from the left to the right in ten frames, 30 in a second.
pub(in crate::player) const MOVING: &str = r#"{
    "w": 100, "h": 50, "fr": 30, "ip": 0, "op": 10,
    "layers": [{ "ty": 4, "ip": 0, "op": 10, "ks": {
        "p": { "a": 1, "k": [
            { "t": 0, "s": [0, 0], "o": { "x": 0.5, "y": 0.5 }, "i": { "x": 0.5, "y": 0.5 } },
            { "t": 10, "s": [100, 0] }
        ] }
    }, "shapes": [
        { "ty": "rc", "p": { "k": [5, 25] }, "s": { "k": [10, 50] }, "r": { "k": 0 } },
        { "ty": "fl", "c": { "k": [1, 0, 0, 1] }, "o": { "k": 100 } }
    ] }]
}"#;

/// As the file of a sticker.
pub(in crate::player) fn packed(animation: &str) -> Vec<u8> {
    let mut packer = GzEncoder::new(Vec::new(), Compression::fast());
    packer.write_all(animation.as_bytes()).unwrap();
    packer.finish().unwrap()
}

fn sticker(animation: &str) -> Sticker {
    let animation = Animation::from_tgs(&packed(animation)).unwrap();
    Sticker::new(animation, (100, 100))
}

/// Where the red is in the middle row.
fn red(frame: &Frame) -> Vec<usize> {
    let row = frame.width as usize * 4;
    let middle = &frame.rgba[frame.height as usize / 2 * row..][..row];
    let is_red = |pixel: &[u8]| pixel == [255, 0, 0, 255];
    middle
        .chunks(4)
        .map(is_red)
        .enumerate()
        .filter(|(_, red)| *red)
        .map(|(x, _)| x)
        .collect()
}

/// A `.gif` of frames in one color each, so many milliseconds long.
fn gif(size: (u32, u32), frames: &[(u8, u32)]) -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("a.gif");
    let mut encoder = GifEncoder::new(File::create(&path).unwrap());
    for (red, length) in frames {
        let picture = RgbaImage::from_pixel(size.0, size.1, Rgba([*red, 0, 0, 255]));
        let delay = Delay::from_saturating_duration(Duration::from_millis(u64::from(*length)));
        encoder
            .encode_frame(image::Frame::from_parts(picture, 0, 0, delay))
            .unwrap();
    }
    drop(encoder);
    (dir, path)
}

#[test]
fn a_file_is_what_it_begins_with() {
    let kinds = [
        (packed(MOVING), Some(Kind::Sticker)),
        (b"GIF89a..".to_vec(), Some(Kind::Gif)),
        (b"\0\0\0\x18ftypmp42".to_vec(), Some(Kind::Mp4)),
        (b"\x1a\x45\xdf\xa3....".to_vec(), Some(Kind::WebM)),
        (b"RIFF....WEBP".to_vec(), None),
        (b"#EXTM3U\n".to_vec(), None),
        (Vec::new(), None),
    ];
    for (start, kind) in kinds {
        assert_eq!(Kind::of(&start), kind, "{start:?}");
    }
}

#[test]
fn a_file_that_is_cut_off_is_not_played() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sticker.tgs");
    let (track, _shown) = track();
    let slots = Arc::default();
    let whole = packed(MOVING);
    for length in [0, 4, whole.len() / 2] {
        std::fs::write(&path, &whole[..length]).unwrap();
        assert!(open(&path, (10, 10), &track, &slots).is_none(), "{length}");
    }
    std::fs::write(&path, whole).unwrap();
    assert!(open(&path, (10, 10), &track, &slots).is_some());
    std::fs::remove_file(&path).unwrap();
    assert!(open(&path, (10, 10), &track, &slots).is_none());
}

#[test]
fn a_sticker_moves_and_begins_again() {
    let mut sticker = sticker(MOVING);
    let shots: Vec<Shot> = (0..11)
        .map_while(|_| sticker.next(Duration::ZERO))
        .collect();
    let size = |shot: &Shot| (shot.frame.width, shot.frame.height);
    assert!(shots.iter().all(|shot| size(shot) == (100, 50)));
    assert_eq!(red(&shots[0].frame), (0..10).collect::<Vec<_>>());
    assert_eq!(red(&shots[5].frame), (50..60).collect::<Vec<_>>());
    assert!(shots[10].frame == shots[0].frame);
    assert_eq!(shots[1].after.as_millis(), 33);
}

#[test]
fn a_sticker_is_drawn_once_as_long_as_there_is_room() {
    let round = |sticker: &mut Sticker| -> Vec<Shot> {
        (0..10)
            .map_while(|_| sticker.next(Duration::ZERO))
            .collect()
    };
    let frames = |shots: Vec<Shot>| shots.into_iter().map(|shot| red(&shot.frame));
    for (room, kept) in [(MAX_KEPT, 10), (1, 1), (0, 0)] {
        let mut sticker = sticker(MOVING);
        sticker.room = room;
        let first = round(&mut sticker);
        assert_eq!(sticker.kept.len(), kept, "with room for {room}");
        // They come from memory, and look the same
        let again = round(&mut sticker);
        assert!(frames(first).eq(frames(again)), "with room for {room}");
        assert_eq!(sticker.kept.len(), kept);
    }
}

#[test]
fn a_late_sticker_leaves_frames_out() {
    let mut sticker = sticker(MOVING);
    sticker.next(Duration::ZERO).unwrap();
    // Two of them would be over already
    let shot = sticker.next(Duration::from_millis(70)).unwrap();
    assert_eq!(red(&shot.frame)[0], 30);
    assert_eq!(shot.after.as_millis(), 100);
    let next = sticker.next(Duration::ZERO).unwrap();
    assert_eq!(red(&next.frame)[0], 40);
}

#[test]
fn a_sticker_faster_than_the_windows_leaves_frames_out() {
    let mut fast = sticker(&MOVING.replace("\"fr\": 30", "\"fr\": 120"));
    fast.next(Duration::ZERO).unwrap();
    let shot = fast.next(Duration::ZERO).unwrap();
    assert_eq!(red(&shot.frame)[0], 20);
    assert_eq!(shot.after.as_millis(), 16);
}

#[test]
fn a_sticker_of_one_frame_stands_still() {
    let mut still = sticker(&MOVING.replacen("\"op\": 10", "\"op\": 1", 1));
    assert!(still.next(Duration::ZERO).is_some());
    assert!(still.next(Duration::ZERO).is_none());
}

#[test]
fn a_gif_is_played_again_and_again_in_its_own_time() {
    let (_dir, path) = gif((40, 20), &[(200, 50), (100, 0), (0, 300)]);
    let mut gif = Gif::new(&path, (10, 10));
    let shots: Vec<Shot> = (0..5).map_while(|_| gif.next(Duration::ZERO)).collect();
    let times: Vec<_> = shots.iter().map(|shot| shot.after.as_millis()).collect();
    assert_eq!(
        times,
        [0, 50, 100, 300, 50],
        "one without a time is shown for 100"
    );
    let reds: Vec<_> = shots.iter().map(|shot| shot.frame.rgba[0]).collect();
    assert_eq!(reds, [200, 100, 0, 200, 100]);
    let first = &shots[0].frame;
    assert_eq!((first.width, first.height, first.rgba.len()), (10, 5, 200));
}

#[test]
fn a_gif_is_not_made_larger() {
    let (_dir, path) = gif((4, 2), &[(200, 50)]);
    let mut gif = Gif::new(&path, (100, 100));
    let shot = gif.next(Duration::ZERO).unwrap();
    assert_eq!((shot.frame.width, shot.frame.height), (4, 2));
    assert!(gif.next(Duration::ZERO).is_none(), "one frame stands still");
}

#[test]
fn a_gif_of_a_huge_size_is_not_read() {
    let (_dir, path) = gif((4, 2), &[(200, 50), (100, 50)]);
    let mut bytes = std::fs::read(&path).unwrap();
    // Its width and height
    bytes[6..10].fill(0xff);
    std::fs::write(&path, bytes).unwrap();
    assert!(Gif::new(&path, (10, 10)).next(Duration::ZERO).is_none());
}

#[test]
fn a_picture_keeps_its_proportions() {
    assert_eq!(fitting((512.0, 512.0), (160, 90)), (90, 90));
    assert_eq!(fitting((640.0, 360.0), (320, 320)), (320, 180));
    assert_eq!(fitting((1000.0, 1.0), (100, 100)), (100, 1));
}
