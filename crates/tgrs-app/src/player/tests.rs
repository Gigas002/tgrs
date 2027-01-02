use std::collections::VecDeque;
use std::sync::mpsc::{Receiver, Sender, channel};

use super::source::tests::{MOVING, packed};
use super::*;

/// Sends on what it shows.
pub(super) struct Shown(Mutex<Sender<Frame>>);

impl Screen for Shown {
    fn show(&self, frame: Frame) {
        // Nobody looks any more
        let _ = lock(&self.0).send(frame);
    }
}

pub(super) fn track() -> (Arc<Track<Shown>>, Receiver<Frame>) {
    let (sender, shown) = channel();
    let track = Track {
        screen: Shown(Mutex::new(sender)),
        control: Control::default(),
    };
    (Arc::new(track), shown)
}

/// A frame of one pixel.
pub(super) fn pixel(red: u8) -> Frame {
    Frame {
        width: 1,
        height: 1,
        rgba: vec![red, 0, 0, 255],
    }
}

/// Gives these frames, and keeps how late it was asked for each.
struct Few(VecDeque<Frame>);

impl Source for Few {
    fn next(&mut self, _late: Duration) -> Option<Shot> {
        let frame = self.0.pop_front()?;
        Some(Shot { frame, after: BEAT })
    }
}

/// A folder with a sticker that moves, and a player whose screens send what they show.
fn with_sticker() -> (
    tempfile::TempDir,
    PathBuf,
    Player<Shown>,
    Receiver<Receiver<Frame>>,
) {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sticker");
    std::fs::write(&path, packed(MOVING)).unwrap();
    let (screens, made) = channel();
    let player = Player::new(move || {
        let (sender, shown) = channel();
        screens.send(shown).unwrap();
        Shown(Mutex::new(sender))
    });
    (dir, path, player, made)
}

#[test]
fn frames_are_shown_in_their_order_until_there_are_no_more() {
    let (track, shown) = track();
    track.play(Box::new(Few([1, 2, 3].map(pixel).into())));
    drop(track);
    let reds: Vec<u8> = shown.iter().map(|frame| frame.rgba[0]).collect();
    assert_eq!(reds, [1, 2, 3]);
}

#[test]
fn a_file_is_played_until_nobody_looks_at_it() {
    let (_dir, path, player, made) = with_sticker();
    let playing = player.play(&path, (40, 40), Spot::Chat);
    let shown = made.recv().unwrap();
    let first = shown.recv().unwrap();
    assert_eq!((first.width, first.height), (40, 20));
    assert!(shown.recv().unwrap() != first, "it moves");
    drop(playing);
    // The thread is over when the screen is gone
    while shown.recv().is_ok() {}
}

#[test]
fn what_is_shown_twice_alike_is_played_once() {
    let (_dir, path, player, _made) = with_sticker();
    let one = player.play(&path, (40, 40), Spot::Chat);
    assert!(Arc::ptr_eq(&one, &player.play(&path, (40, 40), Spot::Chat)));
    let others = [
        player.play(&path, (50, 40), Spot::Chat),
        player.play(&path, (40, 40), Spot::Panel),
    ];
    assert!(others.iter().all(|other| !Arc::ptr_eq(&one, other)));
    drop(others);
    drop(one);
    // The one that is over makes room for the next
    let again = player.play(&path, (40, 40), Spot::Chat);
    assert_eq!(lock(&player.playing).len(), 1);
    drop(again);
}

#[test]
fn a_file_that_is_no_picture_has_no_frames() {
    let (_dir, path, player, made) = with_sticker();
    std::fs::write(&path, "<html>no sticker</html>").unwrap();
    let playing = player.play(&path, (40, 40), Spot::Chat);
    // The thread leaves the screen to the one who has it
    let shown = made.recv().unwrap();
    drop(playing);
    assert!(shown.recv().is_err());
}

#[test]
fn what_is_paused_shows_its_first_frame_and_waits() {
    let (_dir, path, player, made) = with_sticker();
    player.pause(Spot::Chat, true);
    let _still = player.play(&path, (40, 40), Spot::Chat);
    let still = made.recv().unwrap();
    let first = still.recv().unwrap();
    let _moves = player.play(&path, (40, 40), Spot::Panel);
    let moves = made.recv().unwrap();
    // The one beside it isn't paused
    for _ in 0..3 {
        moves.recv().unwrap();
    }
    assert!(still.try_recv().is_err(), "nothing after the first one");
    player.pause(Spot::Chat, false);
    assert!(still.recv().unwrap() != first);
}

#[test]
fn waiting_ends_when_it_is_due_paused_or_stopped() {
    let control = Control::default();
    let far = Instant::now() + Duration::from_secs(3600);
    assert_eq!(control.wait(Instant::now()), Wait::Due);
    control.pause(true);
    std::thread::scope(|scope| {
        let waiting = scope.spawn(|| control.wait(far));
        control.pause(false);
        control.stop();
        assert!(matches!(
            waiting.join().unwrap(),
            Wait::Paused | Wait::Stopped
        ));
    });
    assert_eq!(control.wait(far), Wait::Stopped);
}

#[test]
fn everything_moves_on_the_same_beat() {
    let first = on_beat(Instant::now(), Instant::now());
    for beats in [1, 2, 1000] {
        let due = first + BEAT * beats;
        assert_eq!(on_beat(first, due), due);
        assert_eq!(on_beat(first, due + BEAT / 3), due);
        assert_eq!(on_beat(first, due - BEAT / 3), due);
    }
}

#[test]
fn frames_are_as_large_as_what_they_cover() {
    let gif = (640, 360);
    assert_eq!(frame_size(gif, (100.0, 100.0), false, 1.5), (150, 150));
    assert_eq!(frame_size(gif, (90.0, 90.0), true, 1.0), (160, 90));
    assert_eq!(frame_size(gif, (320.0, 90.0), true, 2.0), (640, 360));
    assert_eq!(frame_size((0, 0), (90.0, 90.0), true, 1.0), (90, 90));
}
