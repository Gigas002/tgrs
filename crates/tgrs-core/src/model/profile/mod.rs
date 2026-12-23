//! What the profile popup shows of a chat: a user's or a group's details.

use super::chat::ChatKind;
use tgrs_i18n::t;

/// Whose full info a profile needs from the backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProfileSource {
    /// A user's.
    User(i64),
    /// A basic group's.
    BasicGroup(i64),
    /// A supergroup's or channel's.
    Supergroup(i64),
}

/// A chat's profile: a person's or bot's for private and secret chats (yours
/// for Saved Messages), the group's or channel's otherwise.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Profile {
    /// The chat.
    pub chat_id: i64,
    /// Private chat, group or channel.
    pub kind: ChatKind,
    /// Whether this is your own profile.
    pub is_me: bool,
    /// A user's full name, or a group's title.
    pub name: String,
    /// Active usernames, without `@`.
    pub usernames: Vec<String>,
    /// Without `+`; empty when hidden.
    pub phone_number: String,
    /// A user's bio or a bot's or group's description.
    pub bio: String,
    /// A user's birthday, e.g. `12.05.1990`.
    pub birthdate: Option<String>,
    /// When a user was last seen, or how many members a group has.
    pub status: String,
    /// The user's ID for users, the chat's otherwise.
    pub id: i64,
    /// Whether the full info (bio, description) is known yet.
    pub is_loaded: bool,
}

impl Profile {
    /// The line under the name: when a user was last seen, or e.g. `3 members`.
    pub fn status_line(&self) -> String {
        match (self.kind, self.status.parse::<i64>()) {
            (ChatKind::Channel, Ok(count)) => t!("profile-subscriber-count", count = count),
            (ChatKind::Group, Ok(count)) => t!("profile-member-count", count = count),
            _ => self.status.clone(),
        }
    }

    /// The rows of the profile as label and value, leaving out empty ones.
    pub fn fields(&self) -> Vec<(&'static str, String)> {
        let is_user = matches!(
            self.kind,
            ChatKind::Private | ChatKind::Bot | ChatKind::Saved | ChatKind::Secret
        );
        let usernames = self
            .usernames
            .iter()
            .map(|name| format!("@{name}"))
            .collect::<Vec<_>>()
            .join(", ");
        let phone = if self.phone_number.is_empty() {
            String::new()
        } else {
            format!("+{}", self.phone_number)
        };
        let bio_label = match self.kind {
            ChatKind::Bot => t!("profile-about"),
            _ if is_user => t!("profile-bio"),
            _ => t!("profile-description"),
        };
        let status_label = match self.kind {
            ChatKind::Channel => t!("profile-subscribers"),
            ChatKind::Group => t!("profile-members"),
            // Not "Last seen online"
            _ if self.status == t!("status-online") => t!("profile-status"),
            _ => t!("profile-last-seen"),
        };
        [
            (t!("profile-username"), usernames),
            (t!("profile-phone"), phone),
            (bio_label, self.bio.clone()),
            (
                t!("profile-birthday"),
                self.birthdate.clone().unwrap_or_default(),
            ),
            (status_label, self.status.clone()),
            (t!("profile-id"), self.id.to_string()),
        ]
        .into_iter()
        .filter(|(_, value)| !value.is_empty())
        .collect()
    }
}

/// Lightweight member row shown in a group/channel Info panel.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemberPreview {
    /// Member's Telegram user ID.
    pub user_id: i64,
    /// Display name.
    pub name: String,
    /// Online / last seen text.
    pub status: String,
    /// True when currently online.
    pub is_online: bool,
    /// Optional role label (`"owner"`, `"admin"`).
    pub role: Option<String>,
}

/// How many members a group has; empty if unknown.
pub fn member_count_text(count: i32) -> String {
    if count > 0 {
        count.to_string()
    } else {
        String::new()
    }
}

#[cfg(test)]
mod tests;
