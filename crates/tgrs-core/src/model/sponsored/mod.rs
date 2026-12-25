//! Official Telegram sponsored messages shown in public channels (Telegram API terms §3.3).

/// An official Telegram sponsored message shown at the bottom of a public channel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsoredMessage {
    /// Unique message identifier within the chat (among ordinary and sponsored messages).
    pub message_id: i64,
    /// True when the label must read "Recommended" instead of "Sponsored".
    pub is_recommended: bool,
    /// Whether the message can be reported to Telegram moderators.
    pub can_be_reported: bool,
    /// Title of the sponsored message.
    pub title: String,
    /// Plain body text (or media caption) of the sponsored message.
    pub body: String,
    /// Action button label (e.g. "View Channel", "Open Link").
    pub button_text: String,
    /// Destination URL provided by the sponsor, if any.
    pub sponsor_url: String,
    /// Optional additional information about the sponsor.
    pub sponsor_info: String,
    /// Optional additional information about the sponsored message.
    pub additional_info: String,
}

impl SponsoredMessage {
    /// Whether the sponsored message has a clickable destination URL.
    pub fn has_url(&self) -> bool {
        !self.sponsor_url.trim().is_empty()
    }

    /// Disclosure lines shown in the "About" overlay, skipping empty entries.
    pub fn disclosure_lines(&self) -> Vec<&str> {
        [self.sponsor_info.trim(), self.additional_info.trim()]
            .into_iter()
            .filter(|s| !s.is_empty())
            .collect()
    }
}

#[cfg(test)]
mod tests;
