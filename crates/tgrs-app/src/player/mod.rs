//! What moves by itself: stickers and GIFs. A [`Player`] prepares the frames in threads of its
//! own, at the size they are shown in, and hands each over when it is due; a toolkit only has to
//! show the one it was given last (its [`Screen`]).
//!
//! Animated stickers are drawn by `tgrs-lottie`, `.gif` files are read by the crate `image`, and
//! videos (video stickers, and GIFs as Telegram sends them) by the program `ffmpeg`, if there is
//! one. What can't be played has no frames: its still picture stays. Nothing can without the
//! feature `playback`.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use source::Slots;
pub use stage::Stage;

#[cfg(feature = "playback")]
mod packed;
#[cfg(feature = "playback")]
mod source;
mod stage;
#[cfg(feature = "playback")]
mod video;

#[cfg(all(test, feature = "playback"))]
mod tests;

#[cfg(not(feature = "playback"))]
mod source {
    use super::{Arc, Path, Screen, Source, Track};

    #[derive(Default)]
    pub(super) struct Slots;

    pub(super) fn open<S: Screen>(
        _: &Path,
        _: (u32, u32),
        _: &Arc<Track<S>>,
        _: &Arc<Slots>,
    ) -> Option<Box<dyn Source>> {
        None
    }
}

/// Frames of everything that moves are due at multiples of this, so that a window is drawn once
/// for all of them.
const BEAT: Duration = Duration::from_nanos(1_000_000_000 / 60);

/// What is this much behind goes on from where it is, and doesn't try to catch up.
const BEHIND: Duration = Duration::from_millis(100);

/// The longest side of a frame, in pixels.
const MAX_SIDE: u32 = 1024;

/// A picture: `width * height * 4` bytes of RGBA, not premultiplied.
#[derive(Clone, PartialEq, Eq)]
pub struct Frame {
    /// In pixels.
    pub width: u32,
    /// In pixels.
    pub height: u32,
    /// Its rows from the top to the bottom.
    pub rgba: Vec<u8>,
}

/// Where the frames of one sticker or GIF go to: what a toolkit shows them with.
pub trait Screen: Send + Sync + 'static {
    /// Shows `frame` instead of the one before it. Called from the thread that prepares them.
    fn show(&self, frame: Frame);
}

/// Where something moves: only what can be looked at does (see [`Player::pause`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spot {
    /// Among the messages.
    Chat,
    /// In a panel over them, such as the one to choose a sticker from.
    Panel,
}

/// How large the frames must be, in pixels, of what has `pixels` of its own and is shown in a
/// box of this `size`, on a display with this `scale`: all of it is seen, or it `covers` the box.
pub fn frame_size(pixels: (i32, i32), size: (f32, f32), covers: bool, scale: f32) -> (u32, u32) {
    let (width, height) = (size.0 * scale, size.1 * scale);
    let own = (pixels.0 as f32, pixels.1 as f32);
    let (width, height) = if covers && own.0 > 0.0 && own.1 > 0.0 {
        let larger = (width / own.0).max(height / own.1);
        (own.0 * larger, own.1 * larger)
    } else {
        (width, height)
    };
    (width.ceil() as u32, height.ceil() as u32)
}

/// A file as large as it is shown somewhere.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    path: PathBuf,
    size: (u32, u32),
    spot: Spot,
}

/// Plays stickers and GIFs, each on a screen of the kind `S`.
pub struct Player<S> {
    screen: Box<dyn Fn() -> S + Send + Sync>,
    playing: Mutex<HashMap<Key, Weak<Playing<S>>>>,
    /// The places where nothing moves now.
    paused: Mutex<Vec<Spot>>,
    slots: Arc<Slots>,
}

impl<S: Screen> Player<S> {
    /// `screen` makes what the frames of one of them are shown on.
    pub fn new(screen: impl Fn() -> S + Send + Sync + 'static) -> Self {
        Self {
            screen: Box::new(screen),
            playing: Mutex::default(),
            paused: Mutex::default(),
            slots: Arc::default(),
        }
    }

    /// Plays the file at `path` again and again until nobody has what this returns. Its frames
    /// have its own proportions and are no larger than `size`, in pixels. What is shown twice
    /// alike is played once.
    pub fn play(&self, path: &Path, size: (u32, u32), spot: Spot) -> Arc<Playing<S>> {
        let key = Key {
            path: path.to_owned(),
            size: (size.0.clamp(1, MAX_SIDE), size.1.clamp(1, MAX_SIDE)),
            spot,
        };
        let mut all = lock(&self.playing);
        if let Some(playing) = all.get(&key).and_then(Weak::upgrade) {
            return playing;
        }
        all.retain(|_, playing| playing.strong_count() > 0);
        let track = Arc::new(Track {
            screen: (self.screen)(),
            control: Control::default(),
        });
        track.control.pause(lock(&self.paused).contains(&spot));
        self.start(&track, &key);
        let playing = Arc::new(Playing { track });
        all.insert(key, Arc::downgrade(&playing));
        playing
    }

    fn start(&self, track: &Arc<Track<S>>, key: &Key) {
        let (track, slots) = (Arc::clone(track), Arc::clone(&self.slots));
        let (path, size) = (key.path.clone(), key.size);
        let played = std::thread::Builder::new()
            .name("tgrs-player".to_owned())
            .spawn(move || {
                if let Some(source) = source::open(&path, size, &track, &slots) {
                    track.play(source);
                }
            });
        if let Err(e) = played {
            tracing::warn!("a sticker or GIF stands still: {e}");
        }
    }

    /// Lets everything in a place stand still, or move on from where it was. What begins there
    /// meanwhile shows its first frame.
    pub fn pause(&self, spot: Spot, paused: bool) {
        {
            let mut all = lock(&self.paused);
            if all.contains(&spot) == paused {
                return;
            }
            all.retain(|other| *other != spot);
            if paused {
                all.push(spot);
            }
        }
        for (key, playing) in lock(&self.playing).iter() {
            if key.spot == spot
                && let Some(playing) = playing.upgrade()
            {
                playing.track.control.pause(paused);
            }
        }
    }
}

/// The next frame and when to show it.
struct Shot {
    frame: Frame,
    /// How long after the frame before it.
    after: Duration,
}

/// Gives the frames of a file, again from the first one after the last.
trait Source {
    /// The next frame to be shown, when the last one was shown `late`: a source that draws its
    /// frames leaves out those that are over by now. Nothing if there are no more, or only the
    /// one that is shown already.
    fn next(&mut self, late: Duration) -> Option<Shot>;
}

/// A sticker or GIF that is played for as long as somebody has this.
pub struct Playing<S> {
    track: Arc<Track<S>>,
}

impl<S> Playing<S> {
    /// What its frames are shown on.
    pub fn screen(&self) -> &S {
        &self.track.screen
    }
}

impl<S> Drop for Playing<S> {
    fn drop(&mut self) {
        self.track.control.stop();
    }
}

/// What the thread that prepares the frames shares with those who show them.
struct Track<S> {
    screen: S,
    control: Control,
}

impl<S: Screen> Track<S> {
    /// Shows the frames when they are due, until it is stopped or there are none.
    fn play(&self, mut source: Box<dyn Source>) {
        let Some(first) = source.next(Duration::ZERO) else {
            return;
        };
        self.screen.show(first.frame);
        let start = Instant::now();
        let mut due = start;
        while let Some(shot) = source.next(due.elapsed()) {
            due += shot.after;
            match self.control.wait(on_beat(start, due)) {
                Wait::Stopped => return,
                Wait::Paused => due = Instant::now(),
                Wait::Due if due.elapsed() > BEHIND => due = Instant::now(),
                Wait::Due => {}
            }
            self.screen.show(shot.frame);
        }
    }
}

/// The beat that is the nearest to `due`; they are counted from the same moment for all.
fn on_beat(start: Instant, due: Instant) -> Instant {
    static FIRST: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    let first = *FIRST.get_or_init(|| start);
    let beats = (due - first + BEAT / 2).as_nanos() / BEAT.as_nanos();
    first + BEAT * u32::try_from(beats).unwrap_or(u32::MAX)
}

/// How waiting for a frame's time ended.
#[derive(Debug, PartialEq, Eq)]
enum Wait {
    Due,
    /// It was paused meanwhile, and goes on now.
    Paused,
    Stopped,
}

/// How the thread of a track is told what to do.
#[derive(Default)]
struct Control {
    state: Mutex<State>,
    changed: Condvar,
}

#[derive(Default)]
struct State {
    stopped: bool,
    paused: bool,
    /// The program that decodes the video: ended from outside, for its reader may wait for it.
    program: Option<std::process::Child>,
}

impl Control {
    fn pause(&self, paused: bool) {
        lock(&self.state).paused = paused;
        self.changed.notify_all();
    }

    fn stop(&self) {
        let mut state = lock(&self.state);
        state.stopped = true;
        if let Some(program) = &mut state.program {
            // It may have ended by itself
            let _ = program.kill();
        }
        drop(state);
        self.changed.notify_all();
    }

    #[cfg(feature = "playback")]
    fn is_stopped(&self) -> bool {
        lock(&self.state).stopped
    }

    /// Waits until `due`, and longer while it is paused.
    fn wait(&self, due: Instant) -> Wait {
        let mut state = lock(&self.state);
        let mut was_paused = false;
        loop {
            if state.stopped {
                return Wait::Stopped;
            }
            if state.paused {
                was_paused = true;
                state = self
                    .changed
                    .wait(state)
                    .unwrap_or_else(PoisonError::into_inner);
                continue;
            }
            let left = due.saturating_duration_since(Instant::now());
            if was_paused || left.is_zero() {
                return if was_paused { Wait::Paused } else { Wait::Due };
            }
            state = self
                .changed
                .wait_timeout(state, left)
                .unwrap_or_else(PoisonError::into_inner)
                .0;
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}
