//! Conversion from TDLib sponsored message types into [`tgrs_core::model::SponsoredMessage`].

use tdlib_rs::enums::MessageContent;
use tgrs_core::model::SponsoredMessage;

/// Converts a TDLib [`tdlib_rs::types::SponsoredMessage`] into [`SponsoredMessage`].
pub fn sponsored_message_from_td(msg: &tdlib_rs::types::SponsoredMessage) -> SponsoredMessage {
    let body = match &msg.content {
        MessageContent::MessageText(t) => t.text.text.clone(),
        MessageContent::MessagePhoto(p) => p.caption.text.clone(),
        MessageContent::MessageVideo(v) => v.caption.text.clone(),
        MessageContent::MessageAnimation(a) => a.caption.text.clone(),
        _ => String::new(),
    };
    SponsoredMessage {
        message_id: msg.message_id,
        is_recommended: msg.is_recommended,
        can_be_reported: msg.can_be_reported,
        title: msg.title.clone(),
        body,
        button_text: msg.button_text.clone(),
        sponsor_url: msg.sponsor.url.clone(),
        sponsor_info: msg.sponsor.info.clone(),
        additional_info: msg.additional_info.clone(),
    }
}

#[cfg(test)]
mod tests;
