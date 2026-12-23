//! Conversions for Telegram notification settings.

use tdlib_rs::enums::NotificationSettingsScope;
use tdlib_rs::types::{ChatNotificationSettings, ScopeNotificationSettings};
use tgrs_core::model::{
    ChatKind, ChatSettings, MUTE_FOREVER, NotificationOption, NotificationScope, ScopeSettings,
};

/// Converts a domain [`NotificationScope`] into TDLib's [`NotificationSettingsScope`].
pub fn scope_to_td(scope: NotificationScope) -> NotificationSettingsScope {
    match scope {
        NotificationScope::PrivateChats => NotificationSettingsScope::PrivateChats,
        NotificationScope::Groups => NotificationSettingsScope::GroupChats,
        NotificationScope::Channels => NotificationSettingsScope::ChannelChats,
    }
}

/// Converts TDLib's [`ScopeNotificationSettings`] into [`ScopeSettings`].
pub fn scope_settings_from_td(
    scope: NotificationScope,
    td: &ScopeNotificationSettings,
) -> ScopeSettings {
    ScopeSettings {
        scope,
        alerts: td.mute_for == 0,
        preview: td.show_preview,
        mentions: !td.disable_mention_notifications,
        pinned_messages: !td.disable_pinned_message_notifications,
    }
}

/// Sets `option` in TDLib's scope settings, keeping the rest.
pub fn apply_scope_option(
    td: &mut ScopeNotificationSettings,
    option: NotificationOption,
    on: bool,
) {
    match option {
        NotificationOption::Alerts => td.mute_for = if on { 0 } else { MUTE_FOREVER },
        NotificationOption::Preview => td.show_preview = on,
        NotificationOption::Mentions => td.disable_mention_notifications = !on,
        NotificationOption::PinnedMessages => td.disable_pinned_message_notifications = !on,
    }
}

/// Converts TDLib's [`ChatNotificationSettings`] into [`ChatSettings`].
pub fn chat_settings_from_td(
    chat_id: i64,
    title: String,
    kind: ChatKind,
    td: &ChatNotificationSettings,
) -> ChatSettings {
    let own = |use_default: bool, value: bool| (!use_default).then_some(value);
    ChatSettings {
        chat_id,
        title,
        scope: NotificationScope::of(kind),
        alerts: own(td.use_default_mute_for, td.mute_for == 0),
        preview: own(td.use_default_show_preview, td.show_preview),
        mentions: own(
            td.use_default_disable_mention_notifications,
            !td.disable_mention_notifications,
        ),
        pinned_messages: own(
            td.use_default_disable_pinned_message_notifications,
            !td.disable_pinned_message_notifications,
        ),
    }
}

/// Sets `option` in TDLib's chat settings, keeping the rest; `None` goes back
/// to the scope's default.
pub fn apply_chat_option(
    td: &mut ChatNotificationSettings,
    option: NotificationOption,
    value: Option<bool>,
) {
    let use_default = value.is_none();
    let on = value.unwrap_or_default();
    match option {
        NotificationOption::Alerts => {
            td.use_default_mute_for = use_default;
            td.mute_for = if on || use_default { 0 } else { MUTE_FOREVER };
        }
        NotificationOption::Preview => {
            td.use_default_show_preview = use_default;
            td.show_preview = on;
        }
        NotificationOption::Mentions => {
            td.use_default_disable_mention_notifications = use_default;
            td.disable_mention_notifications = !on;
        }
        NotificationOption::PinnedMessages => {
            td.use_default_disable_pinned_message_notifications = use_default;
            td.disable_pinned_message_notifications = !on;
        }
    }
}
