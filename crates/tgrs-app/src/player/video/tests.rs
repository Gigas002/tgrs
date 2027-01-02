use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

use super::*;
use crate::player::tests::{pixel, track};

/// Decodes a video that is these pictures; keeps how it was started.
struct Fake {
    pictures: Vec<u8>,
    started: Rc<RefCell<Vec<bool>>>,
}

impl Decoder for Fake {
    fn start(&mut self, forever: bool) -> Option<Box<dyn Read>> {
        self.started.borrow_mut().push(forever);
        let times = if forever { 100 } else { 1 };
        Some(Box::new(io::Cursor::new(self.pictures.repeat(times))))
    }
}

/// A picture as `ffmpeg` writes it.
fn pam(frame: &Frame) -> Vec<u8> {
    let (width, height) = (frame.width, frame.height);
    let head = format!(
        "P7\nWIDTH {width}\nHEIGHT {height}\nDEPTH 4\nMAXVAL 255\nTUPLTYPE RGB_ALPHA\nENDHDR\n"
    );
    [head.as_bytes(), &frame.rgba].concat()
}

type Started = Rc<RefCell<Vec<bool>>>;

/// A video of frames in these colors.
fn video(reds: &[u8]) -> (Video<Fake>, Started) {
    let started = Started::default();
    let decoder = Fake {
        pictures: reds.iter().flat_map(|red| pam(&pixel(*red))).collect(),
        started: Rc::clone(&started),
    };
    (Video::new(decoder), started)
}

/// The colors of the next frames, and how many beats each comes after the one before it.
fn next(video: &mut Video<Fake>, count: usize) -> Vec<(u8, u32)> {
    let shots = (0..count).map_while(|_| video.next(Duration::ZERO));
    shots
        .map(|shot| {
            let beats = shot.after.as_nanos() / BEAT.as_nanos();
            (shot.frame.rgba[0], u32::try_from(beats).unwrap())
        })
        .collect()
}

#[test]
fn a_short_video_is_decoded_once() {
    let (mut video, started) = video(&[1, 1, 2, 3, 3, 3]);
    let shown = next(&mut video, 7);
    let round = [(2, 2), (3, 1), (1, 3)];
    assert_eq!(shown[0].0, 1);
    assert_eq!(shown[1..4], round);
    assert_eq!(shown[4..], round);
    assert_eq!(*started.borrow(), [false]);
}

#[test]
fn a_long_video_is_decoded_as_it_is_played() {
    let (mut video, started) = video(&[1, 1, 2, 3, 3, 3]);
    video.max_kept = 0;
    let shown = next(&mut video, 7);
    let round = [(2, 2), (3, 1), (1, 3)];
    assert_eq!(shown[0].0, 1);
    assert_eq!(shown[1..4], round);
    assert_eq!(shown[4..], round);
    assert_eq!(*started.borrow(), [false, true]);
}

#[test]
fn a_video_that_got_too_long_loses_no_frame() {
    let reds: Vec<u8> = (1..=40).collect();
    let (mut video, _) = video(&reds);
    video.max_kept = 100;
    let shown = next(&mut video, 90);
    let expected: Vec<u8> = reds.iter().copied().cycle().take(90).collect();
    assert_eq!(
        shown.iter().map(|(red, _)| *red).collect::<Vec<_>>(),
        expected
    );
}

#[test]
fn a_video_that_does_not_move_stands_still() {
    let (mut video, started) = video(&[7, 7, 7]);
    assert_eq!(next(&mut video, 5).len(), 1);
    assert_eq!(*started.borrow(), [false]);
}

#[test]
fn what_is_no_picture_is_not_shown() {
    let of = |pictures: Vec<u8>| {
        let started = Started::default();
        let mut video = Video::new(Fake { pictures, started });
        next(&mut video, 3).len()
    };
    let good = pam(&pixel(1));
    assert_eq!(of(good.clone()), 1);
    assert_eq!(of(Vec::new()), 0);
    assert_eq!(of(b"no such file\n".repeat(100)), 0);
    assert_eq!(of(good[..good.len() - 1].to_vec()), 0);
    let text = String::from_utf8_lossy(&good).into_owned();
    for (from, to) in [
        ("WIDTH 1", "WIDTH 70000"),
        ("HEIGHT 1", "HEIGHT 0"),
        ("DEPTH 4", "DEPTH 3"),
    ] {
        assert_eq!(of(text.replace(from, to).into_bytes()), 0, "{to}");
    }
}

#[test]
fn only_so_many_videos_are_decoded_at_once() {
    let slots = Arc::new(Slots::default());
    let mut taken: Vec<_> = (0..MAX_PROGRAMS).map_while(|_| slots.take()).collect();
    assert_eq!(taken.len(), MAX_PROGRAMS);
    assert!(slots.take().is_none());
    taken.pop();
    assert!(slots.take().is_some());
}

#[test]
fn a_file_is_read_as_what_it_is() {
    let of = |transparent| {
        let all = arguments(Path::new("/tmp/-a b:c"), transparent, (90, 60));
        let all: Vec<_> = all
            .iter()
            .map(|a| a.to_string_lossy().into_owned())
            .collect();
        all.join(" ")
    };
    let mp4 = of(false);
    assert!(mp4.contains("-protocol_whitelist file,pipe -f mov -i file:/tmp/-a b:c -map"));
    assert!(
        mp4.contains("'min(iw,90)'") && mp4.contains("'min(ih,60)'"),
        "{mp4}"
    );
    assert!(!mp4.contains("premultiply"));
    let webm = of(true);
    assert!(
        webm.contains("-f matroska -c:v libvpx-vp9 -i file:"),
        "{webm}"
    );
}

/// A video that `ffmpeg` itself makes, 0.3 seconds long: a red bar goes to the right, over
/// nothing. Nothing if the program isn't installed.
fn made(dir: &Path, name: &str, codec: &[&str]) -> Option<PathBuf> {
    let path = dir.join(name);
    let bar = "color=black@0:s=64x32:r=30:d=0.3,format=rgba,\
               geq=r=255:g=0:b=0:a='if(between(X,T*100,T*100+16),255,0)'";
    let status = Command::new("ffmpeg")
        .args(["-nostdin", "-loglevel", "error", "-f", "lavfi", "-i", bar])
        .args(codec)
        .arg(&path)
        .status();
    let Ok(status) = status else {
        eprintln!("not checked: ffmpeg isn't installed");
        return None;
    };
    assert!(status.success());
    Some(path)
}

#[test]
fn ffmpeg_decodes_a_transparent_sticker() {
    let dir = tempfile::tempdir().unwrap();
    let codec = [
        "-c:v",
        "libvpx-vp9",
        "-pix_fmt",
        "yuva420p",
        "-lossless",
        "1",
    ];
    let Some(path) = made(dir.path(), "a.webm", &codec) else {
        return;
    };
    let (track, _shown) = track();
    let slots = Arc::default();
    let decoder = Ffmpeg::new(&path, true, (32, 32), &track, &slots);
    let mut video = Video::new(decoder);
    let shots: Vec<_> = (0..12).map_while(|_| video.next(Duration::ZERO)).collect();
    assert_eq!(shots.len(), 12);
    assert!(matches!(&video.state, State::Kept(kept) if kept.len() == 9));
    assert!(shots[0].frame == shots[9].frame);
    assert_eq!(shots[1].after, BEAT * 2);
    let first = &shots[0].frame;
    assert_eq!((first.width, first.height), (32, 16));
    let [r, g, b, a] = first.rgba[4..8] else {
        unreachable!()
    };
    assert!(r > 230 && g < 25 && b < 25 && a > 250, "{r} {g} {b} {a}");
    assert_eq!(first.rgba[31 * 4 + 3], 0, "nothing beside it");
    // The program is over, and there is room for another one
    assert!(lock(&track.control.state).program.is_none());
    assert_eq!(slots.0.load(Ordering::Relaxed), 0);
}

#[test]
fn ffmpeg_ends_with_what_it_is_for() {
    let dir = tempfile::tempdir().unwrap();
    let Some(path) = made(dir.path(), "a.mp4", &["-pix_fmt", "yuv420p"]) else {
        return;
    };
    let (track, _shown) = track();
    let slots = Arc::default();
    let mut decoder = Ffmpeg::new(&path, false, (64, 64), &track, &slots);
    let mut frames = Frames(BufReader::new(decoder.start(true).unwrap()));
    // More than it is long, for it is played again and again
    for _ in 0..60 {
        assert_eq!(
            frames.next().map(|frame| frame.rgba.len()),
            Some(64 * 32 * 4)
        );
    }
    track.control.stop();
    while frames.next().is_some() {}
    drop(frames);
    assert!(lock(&track.control.state).program.is_none());
    assert!(decoder.start(true).is_none(), "nobody wants it any more");
}
