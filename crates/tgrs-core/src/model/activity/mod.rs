//! What others are doing in a chat right now: typing, recording, choosing
//! a sticker. Telegram repeats an action every few seconds while it lasts.

use std::time::{Duration, Instant};
use tgrs_i18n::t;

use super::td_enums::TdMessageSender;

/// How long an action is shown without being repeated.
pub const ACTIVITY_TIMEOUT: Duration = Duration::from_secs(6);

/// The kinds of actions told apart.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ActivityKind {
    /// Typing a message.
    Typing,
    /// Recording a voice message.
    RecordingVoice,
    /// Recording a video message.
    RecordingVideo,
    /// Sending a file.
    SendingFile,
    /// Choosing a sticker.
    ChoosingSticker,
    /// Something else.
    Other,
}

impl ActivityKind {
    /// E.g. `Ferris is typing…`.
    fn of(self, name: &str) -> String {
        match self {
            Self::Typing => t!("activity-typing-named", name = name),
            Self::RecordingVoice => t!("activity-recording-voice-named", name = name),
            Self::RecordingVideo => t!("activity-recording-video-named", name = name),
            Self::SendingFile => t!("activity-sending-file-named", name = name),
            Self::ChoosingSticker => t!("activity-choosing-sticker-named", name = name),
            Self::Other => t!("activity-busy-named", name = name),
        }
    }

    /// The same, of a private chat's other party, without a name.
    fn alone(self) -> &'static str {
        match self {
            Self::Typing => t!("activity-typing"),
            Self::RecordingVoice => t!("activity-recording-voice"),
            Self::RecordingVideo => t!("activity-recording-video"),
            Self::SendingFile => t!("activity-sending-file"),
            Self::ChoosingSticker => t!("activity-choosing-sticker"),
            Self::Other => t!("activity-busy"),
        }
    }
}

/// Someone's ongoing action in a chat.
#[derive(Debug, Clone, PartialEq)]
pub struct ChatActivity {
    /// Who is doing it.
    pub sender: TdMessageSender,
    /// The forum topic id it is in, if any.
    pub topic_id: Option<i32>,
    /// What they are doing.
    pub kind: ActivityKind,
    /// When it's no longer shown unless repeated.
    pub until: Instant,
}

/// The line under a chat's title, e.g. `Ferris is typing…`; `named` is
/// false in private chats, where it's only `typing…`. `names` are the
/// people acting, with what they do, latest first.
pub fn activity_text(names: &[(String, ActivityKind)], named: bool) -> Option<String> {
    let (first, kind) = names.first()?;
    if !named {
        return Some(kind.alone().to_owned());
    }
    Some(match names.len() {
        1 => kind.of(first),
        2 => {
            let second = &names[1].0;
            if names[1].1 == *kind && *kind == ActivityKind::Typing {
                t!("activity-two-typing", first = first, second = second)
            } else {
                t!("activity-two-busy", first = first, second = second)
            }
        }
        n => t!("activity-many-busy", first = first, others = n - 1),
    })
}

#[cfg(test)]
mod tests;
