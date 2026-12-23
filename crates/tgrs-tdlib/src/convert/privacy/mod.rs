//! Conversions for Telegram privacy settings and rules.

use tdlib_rs::enums::{UserPrivacySetting, UserPrivacySettingRule};
use tdlib_rs::types::{
    UserPrivacySettingRuleAllowChatMembers, UserPrivacySettingRuleAllowUsers,
    UserPrivacySettingRuleRestrictChatMembers, UserPrivacySettingRuleRestrictUsers,
    UserPrivacySettingRules,
};
use tgrs_core::model::{Audience, OtherPrivacyRule, PrivacyRules, PrivacySetting};

/// Converts a domain [`PrivacySetting`] into TDLib's [`UserPrivacySetting`].
pub fn privacy_setting_to_td(setting: PrivacySetting) -> UserPrivacySetting {
    match setting {
        PrivacySetting::LastSeen => UserPrivacySetting::ShowStatus,
        PrivacySetting::PhoneNumber => UserPrivacySetting::ShowPhoneNumber,
        PrivacySetting::FindByPhoneNumber => UserPrivacySetting::AllowFindingByPhoneNumber,
        PrivacySetting::ProfilePhoto => UserPrivacySetting::ShowProfilePhoto,
        PrivacySetting::Bio => UserPrivacySetting::ShowBio,
        PrivacySetting::Birthday => UserPrivacySetting::ShowBirthdate,
        PrivacySetting::ForwardedMessages => UserPrivacySetting::ShowLinkInForwardedMessages,
        PrivacySetting::Calls => UserPrivacySetting::AllowCalls,
        PrivacySetting::ChatInvites => UserPrivacySetting::AllowChatInvites,
    }
}

/// Converts TDLib's [`UserPrivacySettingRules`] into [`PrivacyRules`].
pub fn privacy_rules_from_td(td: &UserPrivacySettingRules) -> PrivacyRules {
    let mut rules = PrivacyRules {
        audience: Audience::Nobody,
        ..PrivacyRules::default()
    };
    let mut everybody = false;
    let mut contacts = false;
    for rule in &td.rules {
        match rule {
            UserPrivacySettingRule::AllowAll => everybody = true,
            UserPrivacySettingRule::AllowContacts => contacts = true,
            UserPrivacySettingRule::RestrictAll => {}
            UserPrivacySettingRule::AllowUsers(r) => {
                rules.always_users.extend(&r.user_ids);
            }
            UserPrivacySettingRule::AllowChatMembers(r) => {
                rules.always_chats.extend(&r.chat_ids);
            }
            UserPrivacySettingRule::RestrictUsers(r) => {
                rules.never_users.extend(&r.user_ids);
            }
            UserPrivacySettingRule::RestrictChatMembers(r) => {
                rules.never_chats.extend(&r.chat_ids);
            }
            UserPrivacySettingRule::AllowBots => rules.other.push(OtherPrivacyRule::AllowBots),
            UserPrivacySettingRule::RestrictBots => {
                rules.other.push(OtherPrivacyRule::RestrictBots)
            }
            UserPrivacySettingRule::RestrictContacts => {
                rules.other.push(OtherPrivacyRule::RestrictContacts)
            }
            UserPrivacySettingRule::AllowPremiumUsers => {
                rules.other.push(OtherPrivacyRule::AllowPremiumUsers)
            }
        }
    }
    rules.audience = if everybody {
        Audience::Everybody
    } else if contacts {
        Audience::Contacts
    } else {
        Audience::Nobody
    };
    rules
}

/// Converts domain [`PrivacyRules`] back to TDLib's [`UserPrivacySettingRules`].
pub fn privacy_rules_to_td(rules_in: &PrivacyRules) -> UserPrivacySettingRules {
    let mut rules = Vec::new();
    if !rules_in.never_users.is_empty() {
        rules.push(UserPrivacySettingRule::RestrictUsers(
            UserPrivacySettingRuleRestrictUsers {
                user_ids: rules_in.never_users.clone(),
            },
        ));
    }
    if !rules_in.never_chats.is_empty() {
        rules.push(UserPrivacySettingRule::RestrictChatMembers(
            UserPrivacySettingRuleRestrictChatMembers {
                chat_ids: rules_in.never_chats.clone(),
            },
        ));
    }
    if !rules_in.always_users.is_empty() {
        rules.push(UserPrivacySettingRule::AllowUsers(
            UserPrivacySettingRuleAllowUsers {
                user_ids: rules_in.always_users.clone(),
            },
        ));
    }
    if !rules_in.always_chats.is_empty() {
        rules.push(UserPrivacySettingRule::AllowChatMembers(
            UserPrivacySettingRuleAllowChatMembers {
                chat_ids: rules_in.always_chats.clone(),
            },
        ));
    }
    for other in &rules_in.other {
        rules.push(match other {
            OtherPrivacyRule::AllowBots => UserPrivacySettingRule::AllowBots,
            OtherPrivacyRule::RestrictBots => UserPrivacySettingRule::RestrictBots,
            OtherPrivacyRule::RestrictContacts => UserPrivacySettingRule::RestrictContacts,
            OtherPrivacyRule::AllowPremiumUsers => UserPrivacySettingRule::AllowPremiumUsers,
        });
    }
    rules.push(match rules_in.audience {
        Audience::Everybody => UserPrivacySettingRule::AllowAll,
        Audience::Contacts => UserPrivacySettingRule::AllowContacts,
        Audience::Nobody => UserPrivacySettingRule::RestrictAll,
    });
    UserPrivacySettingRules { rules }
}
