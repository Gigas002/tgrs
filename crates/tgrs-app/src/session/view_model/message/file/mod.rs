//! Files, songs and voice messages as a circle with what they are called (`[chat] files =
//! "circle"`).

use tgrs_assets::Icon;
use tgrs_core::model::{Media, MediaKind};
use tgrs_i18n::t;

use super::super::amounts;
use crate::theme::chat::{Amounts, Files};

/// How many bars a voice message has whose waveform isn't known.
const BARS: usize = 100;
/// The least height of a bar, and how much higher the highest is, in logical pixels.
const BAR: [u32; 2] = [3, 14];

/// A file as a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileVm {
    /// What is in its circle.
    pub icon: Icon,
    /// It can be downloaded, which a smaller circle on the other tells.
    pub to_download: bool,
    /// What it is called; voice messages have a waveform instead.
    pub name: Option<String>,
    /// How loud a voice message is, see [`bars`].
    pub waveform: Vec<u8>,
    /// How long it is, and how large.
    pub note: String,
    /// What a press on a document with a picture does, in words under the others.
    pub press: Option<&'static str>,
}

/// Media of this `kind` is a row in a message where the theme asks for `files`.
pub(super) fn is_row(kind: MediaKind, files: Files) -> bool {
    use MediaKind::{Audio, Document, Video, VideoNote, Voice};
    files == Files::Circle && matches!(kind, Audio | Document | Video | VideoNote | Voice)
}

impl FileVm {
    /// The row for `media`, with a picture beside it or in place of the circle, or without.
    pub(super) fn new(media: &Media, has_picture: bool, written: Amounts) -> Self {
        let here = media.file.is_downloaded;
        let is_document = media.kind == MediaKind::Document;
        let size = (media.file.size > 0).then(|| amounts::size(media.file.size, written));
        let length = (!is_document).then(|| amounts::length(media.duration_secs, written));
        let size = size.filter(|_| is_document || !here);
        let note: Vec<_> = length.into_iter().chain(size).collect();
        let press = if here {
            t!("bubble-file-open")
        } else {
            t!("bubble-file-download")
        };
        Self {
            icon: match (is_document, here) {
                (false, _) => Icon::Play,
                (true, true) => Icon::FileFilled,
                (true, false) => Icon::DownloadArrow,
            },
            to_download: media.kind == MediaKind::Audio && !here,
            name: (media.kind != MediaKind::Voice).then(|| media.name().to_owned()),
            waveform: media.waveform().to_vec(),
            note: note.join(", "),
            press: (is_document && has_picture).then_some(press),
        }
    }
}

/// How high the bars of a voice message are, in logical pixels: `most` of them at most, for a
/// `waveform` that may have more values, and is flat if it has none.
pub fn bars(waveform: &[u8], most: usize) -> Vec<f32> {
    let flat = [0; BARS];
    let values = if waveform.is_empty() {
        flat.as_slice()
    } else {
        waveform
    };
    let count = most.clamp(1, values.len());
    let [least, more] = BAR;
    let loudest = values
        .iter()
        .copied()
        .max()
        .map_or(1, |value| u32::from(value) + 1);
    let mut bars = Vec::with_capacity(count);
    // Every value adds `count` to it, and a bar is due when that makes as much as all values
    let (mut sum, mut highest) = (0, 0);
    for value in values.iter().map(|value| u32::from(*value)) {
        sum += count;
        if sum < values.len() {
            highest = highest.max(value);
            continue;
        }
        sum -= values.len();
        // A value between two bars belongs to the one it is nearer to
        let is_before = sum < count.div_ceil(2);
        if is_before {
            highest = highest.max(value);
        }
        bars.push((least + (highest * more + loudest / 2) / loudest) as f32);
        highest = if is_before { 0 } else { value };
    }
    bars
}

/// `name`, or as much of its beginning and its end as `fits`.
pub fn elided(name: &str, fits: impl Fn(&str) -> bool) -> String {
    if fits(name) {
        return name.to_owned();
    }
    let letters: Vec<char> = name.chars().collect();
    let keep = |count: usize| -> String {
        let (start, end) = (count.div_ceil(2), count / 2);
        let start = letters.iter().take(start);
        let end = letters.iter().skip(letters.len() - end);
        start.chain(&['…']).chain(end).collect()
    };
    let (mut fitting, mut too_many) = (0, letters.len());
    while too_many - fitting > 1 {
        let count = fitting.midpoint(too_many);
        if fits(&keep(count)) {
            fitting = count;
        } else {
            too_many = count;
        }
    }
    keep(fitting)
}

#[cfg(test)]
mod tests;
