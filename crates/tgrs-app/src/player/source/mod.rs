//! Where the frames of a file come from, by what the file is.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read as _, Seek as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use image::codecs::gif::GifDecoder;
use image::{AnimationDecoder as _, ImageDecoder as _, Limits, imageops};
use tgrs_lottie::Animation;

use super::packed::{MAX_KEPT, Packed};
pub(super) use super::video::Slots;
use super::video::{Ffmpeg, Video};
use super::{Frame, Screen, Shot, Source, Track};

#[cfg(test)]
pub(super) mod tests;

/// The largest side of a `.gif`, in pixels.
const MAX_GIF_SIDE: u32 = 4096;

/// A frame of a `.gif` that is shown shorter than this is shown for [`GIF_DEFAULT`]: such files
/// give no time, and every program shows them so.
const GIF_SHORTEST: Duration = Duration::from_millis(20);
const GIF_DEFAULT: Duration = Duration::from_millis(100);

/// What a file is, by how it begins: its name and what its sender says of it don't count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Sticker,
    Gif,
    Mp4,
    WebM,
}

impl Kind {
    fn of(start: &[u8]) -> Option<Self> {
        match start {
            [0x1f, 0x8b, ..] => Some(Self::Sticker),
            [b'G', b'I', b'F', b'8', ..] => Some(Self::Gif),
            [_, _, _, _, b'f', b't', b'y', b'p', ..] => Some(Self::Mp4),
            [0x1a, 0x45, 0xdf, 0xa3, ..] => Some(Self::WebM),
            _ => None,
        }
    }
}

/// The frames of the file at `path`, no larger than `size`; nothing if it can't be played.
pub(super) fn open<S: Screen>(
    path: &Path,
    size: (u32, u32),
    track: &Arc<Track<S>>,
    slots: &Arc<Slots>,
) -> Option<Box<dyn Source>> {
    let video = |transparent| -> Option<Box<dyn Source>> {
        let decoder = Ffmpeg::new(path, transparent, size, track, slots);
        Some(Box::new(Video::new(decoder)))
    };
    let mut start = [0; 8];
    let mut file = File::open(path).ok()?;
    file.read_exact(&mut start).ok()?;
    match Kind::of(&start)? {
        Kind::Sticker => {
            file.rewind().ok()?;
            let mut bytes = Vec::new();
            file.take(MAX_STICKER).read_to_end(&mut bytes).ok()?;
            match Animation::from_tgs(&bytes) {
                Ok(animation) => Some(Box::new(Sticker::new(animation, size))),
                Err(e) => {
                    tracing::debug!("a sticker stands still: {e}");
                    None
                }
            }
        }
        Kind::Gif => Some(Box::new(Gif::new(path, size))),
        Kind::Mp4 => video(false),
        Kind::WebM => video(true),
    }
}

/// The largest file of an animated sticker; Telegram takes up to 64 KiB.
const MAX_STICKER: u64 = 2 * 1024 * 1024;

/// An animated sticker, drawn frame by frame. Those that were drawn are kept, packed, as long
/// as there is room for them.
struct Sticker {
    animation: Animation,
    size: (u32, u32),
    /// The one to be drawn next.
    frame: u32,
    /// Only each of so many is drawn, for no window shows more than 60 in a second.
    every: u32,
    /// How long a drawn one is shown.
    step: Duration,
    kept: HashMap<u32, Packed>,
    /// How many bytes these may still take.
    room: usize,
}

impl Sticker {
    fn new(animation: Animation, size: (u32, u32)) -> Self {
        let rate = animation.frame_rate();
        let every = (rate / 60.0).ceil().max(1.0) as u32;
        Self {
            size: fitting(animation.size(), size),
            frame: 0,
            every,
            step: Duration::from_secs_f32(every as f32 / rate),
            animation,
            kept: HashMap::new(),
            room: MAX_KEPT,
        }
    }

    fn draw(&mut self, index: u32) -> Shot {
        let (width, height) = self.size;
        let shot = Shot {
            frame: Frame {
                width,
                height,
                rgba: self.animation.render(index, width, height),
            },
            after: self.step,
        };
        if self.room > 0
            && let Some(packed) = Packed::new(&shot)
        {
            self.room = self.room.saturating_sub(packed.bytes());
            self.kept.insert(index, packed);
        }
        shot
    }
}

impl Source for Sticker {
    fn next(&mut self, late: Duration) -> Option<Shot> {
        let frames = self.animation.frames();
        if frames <= self.every && self.frame > 0 {
            return None;
        }
        let over = u32::try_from(late.as_nanos() / self.step.as_nanos().max(1)).unwrap_or(0);
        let ahead = u64::from(over) * u64::from(self.every);
        let index = (u64::from(self.frame) + ahead) % u64::from(frames);
        let index = u32::try_from(index).unwrap_or(0);
        self.frame = index + self.every;
        let kept = self.kept.get(&index).and_then(Packed::shot);
        let mut shot = kept.unwrap_or_else(|| self.draw(index));
        shot.after = self.step.saturating_mul(over.saturating_add(1));
        Some(shot)
    }
}

/// A `.gif`, read from the file again and again.
struct Gif {
    path: PathBuf,
    size: (u32, u32),
    frames: Option<image::Frames<'static>>,
    /// How many of them were shown since the first one.
    shown: u32,
    /// How long the last one is.
    last: Duration,
}

impl Gif {
    fn new(path: &Path, size: (u32, u32)) -> Self {
        Self {
            path: path.to_owned(),
            size,
            frames: None,
            shown: 0,
            last: Duration::ZERO,
        }
    }

    fn open(&self) -> image::ImageResult<image::Frames<'static>> {
        let mut decoder = GifDecoder::new(BufReader::new(File::open(&self.path)?))?;
        let mut limits = Limits::default();
        limits.max_image_width = Some(MAX_GIF_SIDE);
        limits.max_image_height = Some(MAX_GIF_SIDE);
        decoder.set_limits(limits)?;
        Ok(decoder.into_frames())
    }
}

impl Source for Gif {
    fn next(&mut self, _late: Duration) -> Option<Shot> {
        let next = self.frames.as_mut().and_then(|frames| frames.next()?.ok());
        let next = match next {
            Some(next) => next,
            // The first one, or the end: from the beginning, if there was more than one
            None if self.frames.is_some() && self.shown < 2 => return None,
            None => {
                self.shown = 0;
                let frames = self.frames.insert(self.open().ok()?);
                frames.next()?.ok()?
            }
        };
        self.shown += 1;
        let length = Duration::from(next.delay());
        let length = if length < GIF_SHORTEST {
            GIF_DEFAULT
        } else {
            length
        };
        let after = std::mem::replace(&mut self.last, length);
        let picture = next.into_buffer();
        let of = (picture.width() as f32, picture.height() as f32);
        let within = (
            self.size.0.min(picture.width()),
            self.size.1.min(picture.height()),
        );
        let (width, height) = fitting(of, within);
        let picture = if (width, height) == picture.dimensions() {
            picture
        } else {
            imageops::thumbnail(&picture, width, height)
        };
        Some(Shot {
            frame: Frame {
                width,
                height,
                rgba: picture.into_raw(),
            },
            after,
        })
    }
}

/// `size` as large as fits into `within`, at least a pixel.
fn fitting(size: (f32, f32), within: (u32, u32)) -> (u32, u32) {
    let scale = (within.0 as f32 / size.0).min(within.1 as f32 / size.1);
    let side = |side: f32, most: u32| ((side * scale).round() as u32).clamp(1, most);
    (side(size.0, within.0), side(size.1, within.1))
}
