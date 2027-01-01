//! `[sounds]`: custom theme sound packs (WAV, OGG, FLAC, MP3) played when `tgrs` is built
//! with the `theme-sounds` feature.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use super::reader::Reader;
use crate::utils::expand_tilde;

#[cfg(test)]
mod tests;

/// Maximum size of one theme sound file (4 MiB).
pub const MAX_SOUND_BYTES: u64 = 4 * 1024 * 1024;

/// Supported audio file extensions scanned in `[sounds] dir` (in priority order).
pub const EXTENSIONS: [&str; 4] = ["wav", "ogg", "flac", "mp3"];

/// An application event that may play a custom theme sound.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SoundEvent {
    /// An incoming non-silent message arrived.
    Receive,
    /// The user sent a message.
    Send,
    /// An incoming message mentioned the user.
    Mention,
    /// A UI button or chat row interaction triggered a sound.
    Click,
}

impl SoundEvent {
    /// Every supported sound event.
    pub const ALL: &[Self] = &[Self::Receive, Self::Send, Self::Mention, Self::Click];

    /// Its key and conventional filename stem (without extension) in `[sounds]`.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Receive => "receive",
            Self::Send => "send",
            Self::Mention => "mention",
            Self::Click => "click",
        }
    }
}

/// Custom sound pack configuration from `[sounds]`.
#[derive(Debug, Clone, PartialEq)]
pub struct Sounds {
    /// Directory scanned for `<event>.{wav,ogg,flac,mp3}` files, if set.
    pub dir: Option<PathBuf>,
    /// Playback volume from `0.0` (muted) to `1.0` (full).
    pub volume: f32,
    events: BTreeMap<SoundEvent, PathBuf>,
}

impl Default for Sounds {
    fn default() -> Self {
        Self {
            dir: None,
            volume: 1.0,
            events: BTreeMap::new(),
        }
    }
}

impl Sounds {
    /// Audio file path configured for `event`, if any.
    pub fn get(&self, event: SoundEvent) -> Option<&Path> {
        self.events.get(&event).map(PathBuf::as_path)
    }

    /// Whether no events have a sound configured.
    pub fn is_empty(&self) -> bool {
        self.events.is_empty()
    }

    /// Reads `[sounds]` relative to `dir` (with `~` expanded to `home`).
    ///
    /// `dir` is scanned before explicit event keys so per-event entries (or `"none"` to mute
    /// one event from a pack) always take precedence.
    pub(super) fn read(
        &mut self,
        reader: &mut Reader,
        fields: &toml::Table,
        dir: &Path,
        home: &Path,
    ) {
        if let Some(value) = fields.get("volume") {
            self.volume = reader
                .number("[sounds] volume", value, 0.0, 1.0)
                .unwrap_or(self.volume);
        }

        if let Some(value) = fields.get("dir")
            && let Some(raw) = reader.text("[sounds] dir", value)
        {
            let sound_dir = dir.join(expand_tilde(Path::new(&raw), home));
            if sound_dir.is_dir() {
                self.dir = Some(sound_dir.clone());
                for &event in SoundEvent::ALL {
                    for ext in EXTENSIONS {
                        let candidate = sound_dir.join(format!("{}.{ext}", event.name()));
                        if candidate.exists() {
                            match validate_sound(&candidate) {
                                Ok(()) => {
                                    self.events.insert(event, candidate);
                                }
                                Err(why) => {
                                    reader.skip(
                                        &format!("[sounds] dir ({}.{ext})", event.name()),
                                        &why,
                                    );
                                }
                            }
                            break;
                        }
                    }
                }
            } else {
                reader.skip(
                    "[sounds] dir",
                    &format!("{} is not a directory", sound_dir.display()),
                );
            }
        }

        for (name, value) in fields {
            if matches!(name.as_str(), "dir" | "volume") {
                continue;
            }
            let entry = format!("[sounds] {name}");
            let Some(&event) = SoundEvent::ALL.iter().find(|event| event.name() == name) else {
                reader.skip(&entry, "is unknown");
                continue;
            };
            let Some(raw) = reader.text(&entry, value) else {
                continue;
            };
            if raw.eq_ignore_ascii_case("none") {
                self.events.remove(&event);
                continue;
            }
            let path = dir.join(expand_tilde(Path::new(&raw), home));
            match validate_sound(&path) {
                Ok(()) => {
                    self.events.insert(event, path);
                }
                Err(why) => reader.skip(&entry, &why),
            }
        }
    }
}

fn validate_sound(path: &Path) -> Result<(), String> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(str::to_ascii_lowercase);
    if !ext.as_deref().is_some_and(|ext| EXTENSIONS.contains(&ext)) {
        return Err(format!(
            "{} must have one of the extensions: {}",
            path.display(),
            EXTENSIONS.join(", ")
        ));
    }
    let meta = fs::metadata(path)
        .map_err(|error| format!("can't be read from {}: {error}", path.display()))?;
    if !meta.is_file() {
        return Err(format!("{} is not a regular file", path.display()));
    }
    if meta.len() == 0 {
        return Err(format!("{} is empty", path.display()));
    }
    if meta.len() > MAX_SOUND_BYTES {
        return Err(format!(
            "{} is {} bytes, more than the {} byte limit",
            path.display(),
            meta.len(),
            MAX_SOUND_BYTES
        ));
    }
    Ok(())
}
