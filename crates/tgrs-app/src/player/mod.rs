//! What moves by itself: stickers and GIFs. A [`Player`] prepares the frames in threads of its
//! own, at the size they are shown in, and hands each over when it is due; a toolkit only has to
//! show the one it was given last (its [`Screen`]).
//!
//! Animated stickers are drawn by `tgrs-lottie`, `.gif` files are read by the crate `image`, and
//! videos (video stickers, and GIFs as Telegram sends them) by the program `ffmpeg`, if there is
//! one. What can't be played has no frames: its still picture stays.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError, Weak};
use std::time::{Duration, Instant};

use source::Source;
use video::Slots;

mod source;
mod video;

#[cfg(test)]
mod tests;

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
pub enum Place {
    /// Among the messages.
    Chat,
    /// In a panel over them, such as the one to choose a sticker from.
    Panel,
}

/// A file as large as it is shown somewhere.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct Key {
    path: PathBuf,
    size: (u32, u32),
    place: Place,
}

/// Plays stickers and GIFs, each on a screen of the kind `S`.
pub struct Player<S> {
    screen: Box<dyn Fn() -> S + Send + Sync>,
    playing: Mutex<HashMap<Key, Weak<Playing<S>>>>,
    /// The places where nothing moves now.
    paused: Mutex<Vec<Place>>,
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
    pub fn play(&self, path: &Path, size: (u32, u32), place: Place) -> Arc<Playing<S>> {
        let key = Key {
            path: path.to_owned(),
            size: (size.0.clamp(1, MAX_SIDE), size.1.clamp(1, MAX_SIDE)),
            place,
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
        track.control.pause(lock(&self.paused).contains(&place));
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
    pub fn pause(&self, place: Place, paused: bool) {
        {
            let mut all = lock(&self.paused);
            if all.contains(&place) == paused {
                return;
            }
            all.retain(|other| *other != place);
            if paused {
                all.push(place);
            }
        }
        for (key, playing) in lock(&self.playing).iter() {
            if key.place == place
                && let Some(playing) = playing.upgrade()
            {
                playing.track.control.pause(paused);
            }
        }
    }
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
