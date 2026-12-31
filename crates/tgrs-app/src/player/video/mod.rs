//! The frames of a video, decoded by the program `ffmpeg`.
//!
//! A short one is decoded once and kept in memory, packed; `ffmpeg` runs for a longer one as
//! long as it is played, and waits whenever it is ahead.

use std::collections::VecDeque;
use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Read, Write as _};
use std::path::Path;
use std::process::{ChildStdout, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;

use super::source::{Shot, Source};
use super::{BEAT, Frame, MAX_SIDE, Screen, Track, lock};

#[cfg(test)]
mod tests;

/// How many videos are decoded at the same time. More of them wait, still, until one is over
/// or kept in memory.
const MAX_PROGRAMS: usize = 6;

/// How often a video that waits for its turn looks whether it came.
const TURN: Duration = Duration::from_millis(200);

/// How many bytes the packed frames of one video may take.
const MAX_KEPT: usize = 4 * 1024 * 1024;

/// How many videos are being decoded.
#[derive(Default)]
pub(super) struct Slots(AtomicUsize);

impl Slots {
    fn take(self: &Arc<Self>) -> Option<Slot> {
        let one_more = |used| (used < MAX_PROGRAMS).then_some(used + 1);
        self.0
            .try_update(Ordering::Relaxed, Ordering::Relaxed, one_more)
            .ok()
            .map(|_| Slot(Arc::clone(self)))
    }
}

struct Slot(Arc<Slots>);

impl Drop for Slot {
    fn drop(&mut self) {
        self.0.0.fetch_sub(1, Ordering::Relaxed);
    }
}

/// What decodes a video from its beginning.
pub(super) trait Decoder {
    /// Its frames as pictures of the format PAM, one after the other and 60 in a second: once,
    /// or again and again. Nothing if it can't, or needn't any more.
    fn start(&mut self, forever: bool) -> Option<Box<dyn Read>>;
}

/// The program `ffmpeg`.
pub(super) struct Ffmpeg<S> {
    arguments: Vec<OsString>,
    track: Arc<Track<S>>,
    slots: Arc<Slots>,
}

impl<S: Screen> Ffmpeg<S> {
    /// For the video at `path`: a WebM may be `transparent`, any other is an MP4.
    pub fn new(
        path: &Path,
        transparent: bool,
        size: (u32, u32),
        track: &Arc<Track<S>>,
        slots: &Arc<Slots>,
    ) -> Self {
        Self {
            arguments: arguments(path, transparent, size),
            track: Arc::clone(track),
            slots: Arc::clone(slots),
        }
    }

    /// Waits until it is its turn, if it is still to be played then.
    fn slot(&self) -> Option<Slot> {
        loop {
            if self.track.control.is_stopped() {
                return None;
            }
            if let Some(slot) = self.slots.take() {
                return Some(slot);
            }
            self.track.control.wait(Instant::now() + TURN);
        }
    }
}

/// What `ffmpeg` is told. A file comes from anyone, so it is read as what it is and nothing
/// else: no list of other files, no address.
fn arguments(path: &Path, transparent: bool, (width, height): (u32, u32)) -> Vec<OsString> {
    let scale = format!(
        "scale=w='min(iw,{width})':h='min(ih,{height})'\
         :force_original_aspect_ratio=decrease:flags=bilinear"
    );
    // The colors of transparent pixels must not mix with those beside them. ffmpeg's own
    // decoder of VP9 doesn't know transparency
    let (input, filters) = if transparent {
        (
            ["-f", "matroska", "-c:v", "libvpx-vp9"].as_slice(),
            format!(
                "premultiply=inplace=1,{scale},format=gbrap,unpremultiply=inplace=1,format=rgba"
            ),
        )
    } else {
        (["-f", "mov"].as_slice(), format!("{scale},format=rgba"))
    };
    let mut file = OsString::from("file:");
    file.push(path);
    let mut arguments: Vec<OsString> = Vec::new();
    let mut add = |more: &[&str]| arguments.extend(more.iter().map(OsString::from));
    add(&["-nostdin", "-loglevel", "quiet", "-threads", "1"]);
    add(&["-protocol_whitelist", "file,pipe"]);
    add(input);
    add(&["-i"]);
    arguments.push(file);
    let mut add = |more: &[&str]| arguments.extend(more.iter().map(OsString::from));
    add(&["-map", "0:v:0", "-vf", &format!("{filters},fps=60")]);
    add(&["-f", "image2pipe", "-c:v", "pam", "pipe:1"]);
    arguments
}

impl<S: Screen> Decoder for Ffmpeg<S> {
    fn start(&mut self, forever: bool) -> Option<Box<dyn Read>> {
        static MISSING: Once = Once::new();

        let slot = self.slot()?;
        let mut command = Command::new("ffmpeg");
        crate::platform::process::without_window(&mut command);
        if forever {
            command.args(["-stream_loop", "-1"]);
        }
        command
            .args(&self.arguments)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut program = match command.spawn() {
            Ok(program) => program,
            Err(e) => {
                MISSING.call_once(|| {
                    tracing::warn!("GIFs and video stickers stand still without ffmpeg: {e}");
                });
                return None;
            }
        };
        let output = program.stdout.take()?;
        let mut state = lock(&self.track.control.state);
        if state.stopped {
            let _ = program.kill();
        }
        state.program = Some(program);
        drop(state);
        Some(Box::new(Output {
            output,
            track: Arc::clone(&self.track),
            _slot: slot,
        }))
    }
}

/// What a running `ffmpeg` writes; dropping it ends the program.
struct Output<S> {
    output: ChildStdout,
    track: Arc<Track<S>>,
    _slot: Slot,
}

impl<S> Read for Output<S> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.output.read(buf)
    }
}

impl<S> Drop for Output<S> {
    fn drop(&mut self) {
        let program = lock(&self.track.control.state).program.take();
        if let Some(mut program) = program {
            let _ = program.kill();
            let _ = program.wait();
        }
    }
}

/// A frame that waits in memory for its turn.
struct Packed {
    width: u32,
    height: u32,
    after: Duration,
    rgba: Vec<u8>,
}

impl Packed {
    fn new(shot: &Shot) -> Option<Self> {
        let mut packer = DeflateEncoder::new(Vec::new(), Compression::fast());
        packer.write_all(&shot.frame.rgba).ok()?;
        Some(Self {
            width: shot.frame.width,
            height: shot.frame.height,
            after: shot.after,
            rgba: packer.finish().ok()?,
        })
    }

    fn shot(&self) -> Option<Shot> {
        let mut rgba = Vec::with_capacity(self.width as usize * self.height as usize * 4);
        DeflateDecoder::new(self.rgba.as_slice())
            .read_to_end(&mut rgba)
            .ok()?;
        Some(Shot {
            frame: Frame {
                width: self.width,
                height: self.height,
                rgba,
            },
            after: self.after,
        })
    }
}

/// Where the next frame of a video comes from.
enum State {
    New,
    /// The first frame was shown, and no more were read.
    Started(Frames),
    /// First these, then those that are still decoded.
    Running(VecDeque<Packed>, Frames),
    /// All of them are here.
    Kept(VecDeque<Packed>),
    Over,
}

/// The frames of a video.
pub(super) struct Video<D> {
    decoder: D,
    state: State,
    /// The frame that was read last, and for how many beats it is shown already.
    last: Option<Frame>,
    beats: u32,
    max_kept: usize,
}

impl<D: Decoder> Video<D> {
    pub fn new(decoder: D) -> Self {
        Self {
            decoder,
            state: State::New,
            last: None,
            beats: 0,
            max_kept: MAX_KEPT,
        }
    }

    /// The next frame that differs from the one before it.
    fn read(&mut self, frames: &mut Frames) -> Option<Shot> {
        loop {
            let frame = frames.next()?;
            self.beats += 1;
            if self.last.as_ref() != Some(&frame) {
                self.last = Some(frame.clone());
                let beats = std::mem::take(&mut self.beats);
                return Some(Shot {
                    frame,
                    after: BEAT * beats,
                });
            }
        }
    }

    /// Reads the video to its end, or for as long as its frames may be kept.
    fn read_ahead(&mut self, mut frames: Frames) -> State {
        let mut kept = VecDeque::new();
        // The first one is shown already
        if let Some(first) = &self.last {
            let shot = Shot {
                frame: first.clone(),
                after: Duration::ZERO,
            };
            kept.extend(Packed::new(&shot));
        }
        let mut bytes: usize = kept.iter().map(|packed| packed.rgba.len()).sum();
        while bytes <= self.max_kept {
            let Some(shot) = self.read(&mut frames) else {
                if kept.len() < 2 {
                    return State::Over;
                }
                // The first comes again when the last one is over
                kept[0].after = BEAT * (self.beats + 1);
                kept.rotate_left(1);
                return State::Kept(kept);
            };
            let Some(packed) = Packed::new(&shot) else {
                return State::Over;
            };
            bytes += packed.rgba.len();
            kept.push_back(packed);
        }
        kept.pop_front();
        State::Running(kept, frames)
    }
}

impl<D: Decoder> Source for Video<D> {
    fn next(&mut self, _late: Duration) -> Option<Shot> {
        let state = match std::mem::replace(&mut self.state, State::Over) {
            State::Started(frames) => self.read_ahead(frames),
            state => state,
        };
        match state {
            State::New => {
                let mut frames = Frames(BufReader::new(self.decoder.start(false)?));
                let shot = self.read(&mut frames)?;
                self.state = State::Started(frames);
                Some(shot)
            }
            State::Kept(mut kept) => {
                let shot = kept.front()?.shot();
                kept.rotate_left(1);
                self.state = State::Kept(kept);
                shot
            }
            State::Running(mut kept, mut frames) => {
                let shot = match kept.pop_front() {
                    Some(packed) => packed.shot(),
                    None => self.read(&mut frames),
                };
                if shot.is_some() {
                    self.state = State::Running(kept, frames);
                    return shot;
                }
                // The first time is over: from now on it doesn't end
                drop(frames);
                let mut frames = Frames(BufReader::new(self.decoder.start(true)?));
                let shot = self.read(&mut frames)?;
                self.state = State::Running(kept, frames);
                Some(shot)
            }
            State::Started(_) | State::Over => None,
        }
    }
}

/// Reads the pictures that `ffmpeg` writes, one after the other.
struct Frames(BufReader<Box<dyn Read>>);

impl Frames {
    fn next(&mut self) -> Option<Frame> {
        /// More than any head of a picture has.
        const HEAD: u64 = 256;

        let mut head = String::new();
        let mut lines = (&mut self.0).take(HEAD);
        let (mut width, mut height) = (0, 0);
        loop {
            head.clear();
            if lines.read_line(&mut head).ok()? == 0 {
                return None;
            }
            match head.trim_end().split_once(' ') {
                Some(("WIDTH", value)) => width = value.parse().ok()?,
                Some(("HEIGHT", value)) => height = value.parse().ok()?,
                Some(("DEPTH", value)) if value != "4" => return None,
                None if head == "ENDHDR\n" => break,
                _ => {}
            }
        }
        if !(1..=MAX_SIDE).contains(&width) || !(1..=MAX_SIDE).contains(&height) {
            return None;
        }
        let mut rgba = vec![0; width as usize * height as usize * 4];
        self.0.read_exact(&mut rgba).ok()?;
        Some(Frame {
            width,
            height,
            rgba,
        })
    }
}
