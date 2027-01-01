//! Theme sound playback (`[sounds]` in `theme.toml`) behind the opt-in `theme-sounds` feature.
//!
//! When `theme-sounds` is enabled, a lazily spawned background worker decodes and plays WAV,
//! OGG, FLAC, and MP3 files via `rodio` without blocking the UI or backend event loops. When no
//! audio output device is available (e.g. headless environments or CI), playback degrades cleanly
//! to a logged no-op.

#[cfg(feature = "theme-sounds")]
use std::sync::{Mutex, mpsc};
use std::{
    path::PathBuf,
    sync::{Arc, RwLock},
};

use tgrs_core::model::MessageAlert;

use crate::{
    notifier,
    settings::Notifications,
    theme::sounds::{SoundEvent, Sounds},
};

#[cfg(test)]
mod tests;

/// How an incoming message alert should sound.
#[derive(Debug, Clone, PartialEq)]
pub enum AlertSound {
    /// Play a custom theme audio file in-app and suppress the OS notification daemon sound.
    Theme {
        /// Validated path to the theme audio file.
        path: PathBuf,
        /// Volume from `0.0` to `1.0`.
        volume: f32,
    },
    /// Fall back to the freedesktop / Windows sound name configured in `config.toml`.
    Os(String),
    /// Stay silent (silent message, zero volume, or no sound configured).
    Silent,
}

/// Decides which sound to play for an incoming `alert`, giving `[sounds]` priority over
/// `[notifications] sound` when `theme-sounds` is compiled in so users never hear double chimes.
pub fn resolve_alert_sound(
    alert: &MessageAlert,
    notifications: &Notifications,
    sounds: &Sounds,
) -> AlertSound {
    resolve_alert_sound_with(alert, notifications, sounds, cfg!(feature = "theme-sounds"))
}

/// Testable core of [`resolve_alert_sound`] with explicit feature toggle.
pub(crate) fn resolve_alert_sound_with(
    alert: &MessageAlert,
    notifications: &Notifications,
    sounds: &Sounds,
    theme_sounds_enabled: bool,
) -> AlertSound {
    if alert.is_silent {
        return AlertSound::Silent;
    }
    if theme_sounds_enabled && sounds.volume > 0.0 {
        let candidate = if alert.is_mention {
            sounds
                .get(SoundEvent::Mention)
                .or_else(|| sounds.get(SoundEvent::Receive))
        } else {
            sounds.get(SoundEvent::Receive)
        };
        if let Some(path) = candidate {
            return AlertSound::Theme {
                path: path.to_path_buf(),
                volume: sounds.volume,
            };
        }
    }
    match notifier::sound(alert, notifications) {
        Some(name) => AlertSound::Os(name.to_owned()),
        None => AlertSound::Silent,
    }
}

#[cfg(feature = "theme-sounds")]
type SoundTx = mpsc::SyncSender<(PathBuf, f32)>;

/// Non-blocking theme sound player shared by [`crate::bridge::Backend`] and the demo backend.
#[derive(Debug, Clone)]
pub struct SoundPlayer {
    sounds: Arc<RwLock<Sounds>>,
    #[cfg(feature = "theme-sounds")]
    worker: Arc<Mutex<Option<SoundTx>>>,
}

impl Default for SoundPlayer {
    fn default() -> Self {
        Self::new(Sounds::default())
    }
}

impl SoundPlayer {
    /// Creates a player initialized with `sounds`. No audio thread or device is opened until a
    /// sound is actually played.
    pub fn new(sounds: Sounds) -> Self {
        Self {
            sounds: Arc::new(RwLock::new(sounds)),
            #[cfg(feature = "theme-sounds")]
            worker: Arc::new(Mutex::new(None)),
        }
    }

    /// Replaces the active sound pack (e.g. on `theme.toml` hot-reload).
    pub fn set_sounds(&self, sounds: Sounds) {
        *self.sounds.write().unwrap_or_else(|e| e.into_inner()) = sounds;
    }

    /// Snapshot of the currently active sound pack.
    pub fn sounds(&self) -> Sounds {
        self.sounds
            .read()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// Plays the sound configured for `event`, if any.
    pub fn play(&self, event: SoundEvent) {
        let (path, volume) = {
            let sounds = self.sounds.read().unwrap_or_else(|e| e.into_inner());
            if sounds.volume <= 0.0 {
                return;
            }
            match sounds.get(event) {
                Some(path) => (path.to_path_buf(), sounds.volume),
                None => return,
            }
        };
        self.play_file(path, volume);
    }

    /// Plays the sound appropriate for an incoming open-chat alert (silent alerts are ignored).
    pub fn play_open_chat_alert(&self, alert: &MessageAlert) {
        if alert.is_silent {
            return;
        }
        let (path, volume) = {
            let sounds = self.sounds.read().unwrap_or_else(|e| e.into_inner());
            if sounds.volume <= 0.0 {
                return;
            }
            let chosen = if alert.is_mention {
                sounds
                    .get(SoundEvent::Mention)
                    .or_else(|| sounds.get(SoundEvent::Receive))
            } else {
                sounds.get(SoundEvent::Receive)
            };
            match chosen {
                Some(path) => (path.to_path_buf(), sounds.volume),
                None => return,
            }
        };
        self.play_file(path, volume);
    }

    /// Enqueues `path` at `volume` for asynchronous playback when `theme-sounds` is enabled.
    #[cfg(feature = "theme-sounds")]
    pub fn play_file(&self, path: PathBuf, volume: f32) {
        if volume <= 0.0 {
            return;
        }
        let volume = volume.clamp(0.0, 1.0);
        let mut guard = self.worker.lock().unwrap_or_else(|e| e.into_inner());
        let tx = guard.get_or_insert_with(spawn_worker);
        if tx.try_send((path, volume)).is_err() {
            tracing::debug!("theme sound queue full or closed; dropping sound");
        }
    }

    /// No-op when built without the `theme-sounds` feature.
    #[cfg(not(feature = "theme-sounds"))]
    pub fn play_file(&self, _path: PathBuf, _volume: f32) {}
}

#[cfg(feature = "theme-sounds")]
fn spawn_worker() -> SoundTx {
    // Bounded queue prevents rapid UI clicks from building an unbounded backlog.
    const QUEUE_CAPACITY: usize = 16;
    let (tx, rx) = mpsc::sync_channel::<(PathBuf, f32)>(QUEUE_CAPACITY);
    let spawned = std::thread::Builder::new()
        .name("tgrs-sounds".into())
        .spawn(move || run_worker(rx));
    if let Err(e) = spawned {
        tracing::warn!("could not start theme sound worker: {e}");
    }
    tx
}

#[cfg(feature = "theme-sounds")]
fn run_worker(rx: mpsc::Receiver<(PathBuf, f32)>) {
    use std::{fs::File, io::BufReader};

    use rodio::{Decoder, DeviceSinkBuilder, Player};

    use crate::theme::sounds::MAX_SOUND_BYTES;

    let mut sink: Option<rodio::MixerDeviceSink> = None;
    let mut failed_device = false;

    while let Ok((path, volume)) = rx.recv() {
        if failed_device {
            continue;
        }
        let active_sink = match sink.as_ref() {
            Some(s) => s,
            None => match DeviceSinkBuilder::open_default_sink() {
                Ok(mut opened) => {
                    opened.log_on_drop(false);
                    sink.insert(opened)
                }
                Err(e) => {
                    tracing::warn!("theme sounds disabled (no audio output device): {e}");
                    failed_device = true;
                    continue;
                }
            },
        };
        let meta = match std::fs::metadata(&path) {
            Ok(meta) if meta.is_file() && meta.len() > 0 && meta.len() <= MAX_SOUND_BYTES => meta,
            Ok(_) => {
                tracing::debug!(path = %path.display(), "skipping unusable theme sound file");
                continue;
            }
            Err(e) => {
                tracing::debug!(path = %path.display(), "could not read theme sound: {e}");
                continue;
            }
        };
        let _ = meta;
        let file = match File::open(&path) {
            Ok(file) => file,
            Err(e) => {
                tracing::debug!(path = %path.display(), "could not open theme sound: {e}");
                continue;
            }
        };
        let source = match Decoder::try_from(BufReader::new(file)) {
            Ok(source) => source,
            Err(e) => {
                tracing::warn!(path = %path.display(), "could not decode theme sound: {e}");
                continue;
            }
        };
        let player = Player::connect_new(active_sink.mixer());
        player.set_volume(volume);
        player.append(source);
        player.detach();
    }
}
