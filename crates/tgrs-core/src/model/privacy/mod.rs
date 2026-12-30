//! Privacy settings: who sees your last seen time, phone number, profile
//! photo and more, with people and groups as exceptions.

use tgrs_i18n::t;

/// A setting the privacy popup changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PrivacySetting {
    /// Last seen and online.
    LastSeen,
    /// The phone number.
    PhoneNumber,
    /// Being found by phone number.
    FindByPhoneNumber,
    /// The profile photo.
    ProfilePhoto,
    /// The bio.
    Bio,
    /// The birthday.
    Birthday,
    /// Links to forwarded messages.
    ForwardedMessages,
    /// Calls.
    Calls,
    /// Invitations to chats.
    ChatInvites,
}

impl PrivacySetting {
    /// Every setting, in the order shown.
    pub const ALL: [Self; 9] = [
        Self::LastSeen,
        Self::PhoneNumber,
        Self::FindByPhoneNumber,
        Self::ProfilePhoto,
        Self::Bio,
        Self::Birthday,
        Self::ForwardedMessages,
        Self::Calls,
        Self::ChatInvites,
    ];

    /// The setting's name, as shown.
    pub fn label(self) -> &'static str {
        match self {
            Self::LastSeen => t!("privacy-last-seen-online"),
            Self::PhoneNumber => t!("privacy-phone-number"),
            Self::FindByPhoneNumber => t!("privacy-find-me-by-number"),
            Self::ProfilePhoto => t!("privacy-profile-photo"),
            Self::Bio => t!("privacy-bio"),
            Self::Birthday => t!("privacy-birthday"),
            Self::ForwardedMessages => t!("privacy-link-in-forwards"),
            Self::Calls => t!("privacy-calls"),
            Self::ChatInvites => t!("privacy-invites-to-groups"),
        }
    }

    /// The audiences Telegram takes for it: no one can't be kept from
    /// finding you by your number.
    pub fn audiences(self) -> &'static [Audience] {
        match self {
            Self::FindByPhoneNumber => &[Audience::Everybody, Audience::Contacts],
            _ => &[Audience::Everybody, Audience::Contacts, Audience::Nobody],
        }
    }

    /// Whether people and groups can be exceptions to it.
    pub fn has_exceptions(self) -> bool {
        self != Self::FindByPhoneNumber
    }
}

/// Who a setting is for, apart from its exceptions.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Audience {
    /// Everybody.
    #[default]
    Everybody,
    /// Contacts only.
    Contacts,
    /// Nobody.
    Nobody,
}

impl Audience {
    /// The audience's name, as shown.
    pub fn label(self) -> &'static str {
        match self {
            Self::Everybody => t!("privacy-everybody"),
            Self::Contacts => t!("privacy-my-contacts"),
            Self::Nobody => t!("privacy-nobody"),
        }
    }

    /// The next of `allowed`, wrapping around (returns `self` if `allowed` is empty).
    pub fn next(self, allowed: &[Audience]) -> Audience {
        if allowed.is_empty() {
            return self;
        }
        let index = allowed.iter().position(|a| *a == self).unwrap_or(0);
        allowed[(index + 1) % allowed.len()]
    }
}

/// How a person is treated by a setting.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exception {
    /// Always allowed, whatever the audience.
    Always,
    /// Never allowed.
    Never,
}

/// Extra privacy rules (such as bots or Premium users) preserved across edits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OtherPrivacyRule {
    /// Bots are allowed.
    AllowBots,
    /// Bots are restricted.
    RestrictBots,
    /// Contacts are restricted.
    RestrictContacts,
    /// Telegram Premium users are allowed.
    AllowPremiumUsers,
}

/// A setting's rules, as an audience and exceptions.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrivacyRules {
    /// Who, before the exceptions.
    pub audience: Audience,
    /// Users always allowed.
    pub always_users: Vec<i64>,
    /// Chats whose members are always allowed.
    pub always_chats: Vec<i64>,
    /// Users never allowed.
    pub never_users: Vec<i64>,
    /// Chats whose members are never allowed.
    pub never_chats: Vec<i64>,
    /// Rules about bots and Premium users, kept as they are.
    pub other: Vec<OtherPrivacyRule>,
}

impl PrivacyRules {
    /// How `user_id` is an exception; None when they follow the audience.
    pub fn exception(&self, user_id: i64) -> Option<Exception> {
        if self.always_users.contains(&user_id) {
            Some(Exception::Always)
        } else if self.never_users.contains(&user_id) {
            Some(Exception::Never)
        } else {
            None
        }
    }

    /// Makes `user_id` an exception, or follow the audience again with None.
    pub fn set_exception(&mut self, user_id: i64, exception: Option<Exception>) {
        self.always_users.retain(|id| *id != user_id);
        self.never_users.retain(|id| *id != user_id);
        match exception {
            Some(Exception::Always) => self.always_users.push(user_id),
            Some(Exception::Never) => self.never_users.push(user_id),
            None => {}
        }
    }

    /// The audience with its exceptions, e.g. `My contacts (+2, −1)`.
    pub fn summary(&self) -> String {
        let always = self.always_users.len() + self.always_chats.len();
        let never = self.never_users.len() + self.never_chats.len();
        let mut counts = Vec::new();
        if always > 0 {
            counts.push(format!("+{always}"));
        }
        if never > 0 {
            counts.push(format!("−{never}"));
        }
        if counts.is_empty() {
            self.audience.label().to_owned()
        } else {
            format!("{} ({})", self.audience.label(), counts.join(", "))
        }
    }
}

/// What the privacy popup shows.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PrivacySettings {
    /// Each setting with its rules.
    pub rules: Vec<(PrivacySetting, PrivacyRules)>,
    /// Others see when you read their messages in private chats; turning
    /// it off hides theirs from you too (without Premium).
    pub show_read_date: bool,
}

impl PrivacySettings {
    /// `setting`'s rules.
    pub fn rules(&self, setting: PrivacySetting) -> Option<&PrivacyRules> {
        self.rules
            .iter()
            .find(|(s, _)| *s == setting)
            .map(|(_, rules)| rules)
    }

    /// `setting`'s rules, to change.
    pub fn rules_mut(&mut self, setting: PrivacySetting) -> Option<&mut PrivacyRules> {
        self.rules
            .iter_mut()
            .find(|(s, _)| *s == setting)
            .map(|(_, rules)| rules)
    }
}
