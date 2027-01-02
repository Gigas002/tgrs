//! Files, songs and voice messages as a circle with what they are called (`[chat] files =
//! "circle"`).

use tgrs_assets::Icon;
use tgrs_core::model::{Media, MediaKind, MessageEntry};
use tgrs_i18n::t;

use super::{super::amounts, MediaVm, MessageVm};
use crate::{
    session::Session,
    theme::chat::{Amounts, Files},
};

/// How many bars a voice message has whose waveform isn't known.
const BARS: usize = 100;
/// The least height of a bar, and how much higher the highest is, in logical pixels.
const BAR: [u32; 2] = [3, 14];

/// A file as a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileVm {
    /// What is in its circle.
    pub icon: Icon,
    /// What is in a smaller circle on that, if there is one: it says that a song can be downloaded.
    pub badge: Option<Icon>,
    /// It is downloaded.
    pub here: bool,
    /// What it is called; voice messages have a waveform instead.
    pub name: Option<String>,
    /// How loud a voice message is, see [`bars`].
    pub waveform: Vec<u8>,
    /// How long it is, and how large; while it is loaded, how much of it is there.
    pub note: String,
    /// What a press on a document with a picture does, in words under the others.
    pub press: Option<&'static str>,
}

/// What is right over or under a file in its bubble.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Beside {
    /// The edge of the bubble.
    Nothing,
    /// Another file of the same album.
    File,
    /// What one of these says.
    Words,
    /// Something else.
    Other,
}

/// A file where it is in a bubble.
#[derive(Debug, Clone, Copy)]
pub struct FileRow<'a> {
    /// The message it is in: that of the bubble, or one of its album.
    pub message: &'a MessageVm,
    /// Its picture.
    pub media: &'a MediaVm,
    /// It.
    pub file: &'a FileVm,
    /// What is over it, and under it.
    pub beside: [Beside; 2],
}

/// The files of `message`: its own, or those of its album, where there is something else `over`
/// and `under` all of them or not.
pub fn rows<'a>(message: &'a MessageVm, [over, under]: [bool; 2]) -> Vec<FileRow<'a>> {
    let other = |is_there: bool| {
        if is_there {
            Beside::Other
        } else {
            Beside::Nothing
        }
    };
    let between = |has_words: bool| {
        if has_words {
            Beside::Words
        } else {
            Beside::File
        }
    };
    let row = |message: &'a MessageVm, beside| {
        let media = message.media.as_ref()?;
        Some(FileRow {
            message,
            media,
            file: media.file.as_ref()?,
            beside,
        })
    };
    let files = &message.files;
    if files.is_empty() {
        return row(message, [other(over), other(under)])
            .into_iter()
            .collect();
    }
    let rows = files.iter().enumerate().filter_map(|(at, each)| {
        let above = match at.checked_sub(1) {
            Some(before) => between(files[before].has_words()),
            None => other(over),
        };
        let has_next = at + 1 < files.len();
        let below = if each.has_words() || has_next {
            between(each.has_words())
        } else {
            other(under)
        };
        row(each, [above, below])
    });
    rows.collect()
}

/// Media of this `kind` is a row in a message where the theme asks for `files`.
pub(super) fn is_row(kind: MediaKind, files: Files) -> bool {
    use MediaKind::{Audio, Document, Video, VideoNote, Voice};
    files == Files::Circle && matches!(kind, Audio | Document | Video | VideoNote | Voice)
}

impl Session {
    /// `msg` of the chat `chat_id` is a voice or round video message that nobody it was sent to
    /// has played. Telegram doesn't count who did in old posts, so those are like played ones.
    pub(in crate::session) fn is_unheard(&self, chat_id: i64, msg: &MessageEntry) -> bool {
        /// What the ids of channels and supergroups are under.
        const CHANNELS: i64 = -1_000_000_000_000;
        /// How long those count it, in seconds.
        const COUNTED: i64 = 7 * 24 * 60 * 60;
        let age = self.clock.now_unix() - i64::from(msg.timestamp());
        msg.is_unheard() && (chat_id > CHANNELS || age < COUNTED)
    }
}

impl FileVm {
    /// The row for `media` that is `here` or not, with a picture beside it or in place of the
    /// circle, or without.
    pub(super) fn new(media: &Media, [here, has_picture]: [bool; 2], written: Amounts) -> Self {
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
            badge: (media.kind == MediaKind::Audio && !here).then_some(Icon::DownloadArrow),
            here,
            name: (media.kind != MediaKind::Voice).then(|| media.name().to_owned()),
            waveform: media.waveform().to_vec(),
            note: note.join(", "),
            press: (is_document && has_picture).then_some(press),
        }
    }

    /// The same while it is being loaded, which a press stops; `loaded` says how much is there.
    pub(super) fn while_loading(self, loaded: String) -> Self {
        let (icon, badge) = match self.badge {
            Some(_) => (self.icon, Some(Icon::Close)),
            None => (Icon::Close, None),
        };
        Self {
            icon,
            badge,
            note: loaded,
            press: self.press.map(|_| t!("bubble-file-cancel")),
            ..self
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
