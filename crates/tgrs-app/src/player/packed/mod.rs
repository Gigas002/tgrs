//! Frames that wait in memory for their turn, packed: to unpack one takes about a tenth of the
//! time that it takes to draw it.

use std::io::{Read as _, Write as _};
use std::time::Duration;

use flate2::Compression;
use flate2::read::DeflateDecoder;
use flate2::write::DeflateEncoder;

use super::{Frame, Shot};

/// How many bytes the packed frames of one sticker or video may take.
pub(super) const MAX_KEPT: usize = 4 * 1024 * 1024;

/// A frame and when to show it.
pub(super) struct Packed {
    width: u32,
    height: u32,
    pub after: Duration,
    rgba: Vec<u8>,
}

impl Packed {
    pub fn new(shot: &Shot) -> Option<Self> {
        let mut packer = DeflateEncoder::new(Vec::new(), Compression::fast());
        packer.write_all(&shot.frame.rgba).ok()?;
        Some(Self {
            width: shot.frame.width,
            height: shot.frame.height,
            after: shot.after,
            rgba: packer.finish().ok()?,
        })
    }

    pub fn shot(&self) -> Option<Shot> {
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

    /// How many bytes it takes.
    pub fn bytes(&self) -> usize {
        self.rgba.len()
    }
}
