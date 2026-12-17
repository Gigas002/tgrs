//! Conversions for chat activity and forum topic identifiers.

use tdlib_rs::enums::{ChatAction, MessageTopic};
use tgrs_core::model::ActivityKind;

/// Converts a TDLib [`ChatAction`] into [`ActivityKind`], returning `None` for cancel.
pub fn activity_kind_from_td(action: &ChatAction) -> Option<ActivityKind> {
    Some(match action {
        ChatAction::Cancel => return None,
        ChatAction::Typing => ActivityKind::Typing,
        ChatAction::RecordingVoiceNote => ActivityKind::RecordingVoice,
        ChatAction::RecordingVideo | ChatAction::RecordingVideoNote => ActivityKind::RecordingVideo,
        ChatAction::UploadingVideo(_)
        | ChatAction::UploadingVoiceNote(_)
        | ChatAction::UploadingPhoto(_)
        | ChatAction::UploadingDocument(_)
        | ChatAction::UploadingVideoNote(_) => ActivityKind::SendingFile,
        ChatAction::ChoosingSticker => ActivityKind::ChoosingSticker,
        _ => ActivityKind::Other,
    })
}

/// Extracts a forum topic id from a TDLib [`MessageTopic`], if it is a forum topic.
pub fn topic_id_from_td(topic: Option<&MessageTopic>) -> Option<i32> {
    match topic {
        Some(MessageTopic::Forum(forum)) => Some(forum.forum_topic_id),
        _ => None,
    }
}
