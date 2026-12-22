//! The account and its settings: sessions, storage, blocked people, privacy,
//! notifications, the profile. After a change, what Telegram has is loaded again.

use tgrs_core::model::{format_size, profile_change_failure};

use super::Backend;
use crate::bridge::types::{BackendCommand, BackendEvent, Panel};

impl Backend {
    /// Tells `panel` can't be shown and why.
    fn no_panel(&self, panel: Panel, what: &str, error: &str) {
        self.error(format!("No {what}: {error}"));
        self.emit(BackendEvent::PanelFailed(panel));
    }

    async fn load_sessions(&self) {
        match self.requests.active_sessions().await {
            Ok(sessions) => self.emit(BackendEvent::SessionsLoaded(sessions)),
            Err(e) => self.no_panel(Panel::Sessions, "sessions", &e.message),
        }
    }

    async fn load_storage(&self) {
        match self.requests.storage_usage().await {
            Ok(usage) => self.emit(BackendEvent::StorageLoaded(usage)),
            Err(e) => self.no_panel(Panel::Storage, "storage usage", &e.message),
        }
    }

    async fn load_blocked(&self) {
        match self.requests.blocked_senders().await {
            Ok(blocked) => self.emit(BackendEvent::BlockedLoaded(blocked)),
            Err(e) => self.no_panel(Panel::Blocked, "blocked list", &e.message),
        }
    }

    async fn load_privacy(&self) {
        match self.requests.privacy_settings().await {
            Ok(settings) => self.emit(BackendEvent::PrivacyLoaded(settings)),
            Err(e) => self.no_panel(Panel::Privacy, "privacy settings", &e.message),
        }
    }

    async fn load_notifications(&self, chat_id: Option<i64>) {
        match self.requests.notification_settings(chat_id).await {
            Ok(settings) => self.emit(BackendEvent::NotificationSettingsLoaded(settings)),
            Err(e) => self.no_panel(Panel::Notifications, "notification settings", &e.message),
        }
    }

    pub(super) async fn run_account(&self, command: BackendCommand) {
        let requests = &self.requests;
        match command {
            BackendCommand::LoadSessions => self.load_sessions().await,
            BackendCommand::TerminateSession { id, name } => {
                match requests.terminate_session(id).await {
                    Ok(()) => self.status(format!("{name}: logged out")),
                    Err(e) => self.error(format!("Can't log out {name}: {}", e.message)),
                }
                self.load_sessions().await;
            }
            BackendCommand::ConfirmSession { id, name } => {
                match requests.confirm_session(id).await {
                    Ok(()) => self.status(format!("{name}: confirmed")),
                    Err(e) => self.error(format!("Can't confirm {name}: {}", e.message)),
                }
                self.load_sessions().await;
            }
            BackendCommand::TerminateAllOtherSessions => {
                match requests.terminate_other_sessions().await {
                    Ok(()) => self.status("Every other session logged out"),
                    Err(e) => self.error(format!("Can't log out other sessions: {}", e.message)),
                }
                self.load_sessions().await;
            }

            BackendCommand::LoadStorage => self.load_storage().await,
            BackendCommand::ClearCache(chat_id) => {
                match requests.clear_cache(chat_id).await {
                    Ok(freed) => self.status(format!("Freed {}", format_size(freed))),
                    Err(e) => self.error(format!("Can't clear the cache: {}", e.message)),
                }
                self.load_storage().await;
            }
            BackendCommand::TrimCache => {
                let limits = self.config.media;
                match requests
                    .trim_cache(limits.cache_max_size, limits.cache_max_age)
                    .await
                {
                    Ok(freed) if freed > 0 => {
                        tracing::info!("trimmed the file cache by {freed} bytes");
                        self.status(format!("Cache trimmed: freed {}", format_size(freed)));
                    }
                    Ok(_) => {}
                    Err(e) => self.error(format!("Can't trim the cache: {}", e.message)),
                }
            }

            BackendCommand::LoadBlocked => self.load_blocked().await,
            BackendCommand::UnblockSender(sender) => {
                let name = self
                    .store
                    .sender_name(sender)
                    .unwrap_or_else(|| "Someone".to_owned());
                match requests.set_sender_blocked(sender, false).await {
                    Ok(()) => self.status(format!("{name}: unblocked")),
                    Err(e) => self.error(format!("Can't unblock {name}: {}", e.message)),
                }
                self.load_blocked().await;
            }

            BackendCommand::LoadPrivacy => self.load_privacy().await,
            BackendCommand::SetShowReadDate(show) => {
                if let Err(e) = requests.set_show_read_date(show).await {
                    self.error(format!("Can't change Read time: {}", e.message));
                }
                self.load_privacy().await;
            }
            BackendCommand::SetPrivacyRules(setting, rules) => {
                if let Err(e) = requests.set_privacy_rules(setting, &rules).await {
                    self.error(format!("Can't change {}: {}", setting.label(), e.message));
                }
                self.load_privacy().await;
            }

            BackendCommand::LoadNotificationSettings(chat_id) => {
                self.load_notifications(chat_id).await;
            }
            BackendCommand::SetNotificationOption {
                target,
                option,
                value,
                chat_id,
            } => {
                if let Err(e) = requests
                    .set_notification_option(target, option, value)
                    .await
                {
                    self.error(format!(
                        "Can't change {}: {}",
                        option.label().to_lowercase(),
                        e.message
                    ));
                }
                self.load_notifications(chat_id).await;
            }

            BackendCommand::SaveProfile(changes) => {
                // In order; the rest waits for a failed change to be fixed
                for change in changes {
                    if let Err(e) = requests.change_profile(&change).await {
                        let (field, message) = profile_change_failure(&change, &e.message);
                        self.emit(BackendEvent::ProfileNotSaved { field, message });
                        return;
                    }
                }
                self.emit(BackendEvent::ProfileSaved);
                self.changed(true, true);
            }
            other => tracing::error!("no request for {other:?}"),
        }
    }
}
