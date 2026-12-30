//! The account and its settings: sessions, storage, blocked people, privacy,
//! notifications, the profile. After a change, what Telegram has is loaded again.

use tgrs_core::model::{format_size, profile_change_failure};
use tgrs_i18n::t;

use super::Backend;
use crate::bridge::types::{BackendCommand, BackendEvent, Panel};

impl Backend {
    /// Tells `panel` can't be shown and why.
    fn no_panel(&self, panel: Panel, what: &str, error: &str) {
        self.error(t!("account-no", what = what, error = error));
        self.emit(BackendEvent::PanelFailed(panel));
    }

    async fn load_sessions(&self) {
        match self.requests.active_sessions().await {
            Ok(sessions) => self.emit(BackendEvent::SessionsLoaded(sessions)),
            Err(e) => self.no_panel(Panel::Sessions, t!("account-sessions"), &e.message),
        }
    }

    async fn load_storage(&self) {
        match self.requests.storage_usage().await {
            Ok(usage) => self.emit(BackendEvent::StorageLoaded(usage)),
            Err(e) => self.no_panel(Panel::Storage, t!("account-storage-usage"), &e.message),
        }
    }

    async fn load_blocked(&self) {
        match self.requests.blocked_senders().await {
            Ok(blocked) => self.emit(BackendEvent::BlockedLoaded(blocked)),
            Err(e) => self.no_panel(Panel::Blocked, t!("account-blocked-list"), &e.message),
        }
    }

    async fn load_privacy(&self) {
        match self.requests.privacy_settings().await {
            Ok(settings) => self.emit(BackendEvent::PrivacyLoaded(settings)),
            Err(e) => self.no_panel(Panel::Privacy, t!("account-privacy-settings"), &e.message),
        }
    }

    async fn load_notifications(&self, chat_id: Option<i64>) {
        match self.requests.notification_settings(chat_id).await {
            Ok(settings) => self.emit(BackendEvent::NotificationSettingsLoaded(settings)),
            Err(e) => self.no_panel(
                Panel::Notifications,
                t!("account-notification-settings"),
                &e.message,
            ),
        }
    }

    pub(super) async fn run_account(&self, command: BackendCommand) {
        let requests = &self.requests;
        match command {
            BackendCommand::LoadSessions => self.load_sessions().await,
            BackendCommand::TerminateSession { id, name } => {
                match requests.terminate_session(id).await {
                    Ok(()) => self.status(t!("account-logged-out", name = name)),
                    Err(e) => {
                        self.error(t!("account-cant-log-out", name = name, error = e.message))
                    }
                }
                self.load_sessions().await;
            }
            BackendCommand::ConfirmSession { id, name } => {
                match requests.confirm_session(id).await {
                    Ok(()) => self.status(t!("account-confirmed", name = name)),
                    Err(e) => {
                        self.error(t!("account-cant-confirm", name = name, error = e.message))
                    }
                }
                self.load_sessions().await;
            }
            BackendCommand::TerminateAllOtherSessions => {
                match requests.terminate_other_sessions().await {
                    Ok(()) => self.status(t!("account-every-other-session-logged-out")),
                    Err(e) => {
                        self.error(t!("account-cant-log-out-other-sessions", error = e.message))
                    }
                }
                self.load_sessions().await;
            }

            BackendCommand::LoadStorage => self.load_storage().await,
            BackendCommand::ClearCache(chat_id) => {
                match requests.clear_cache(chat_id).await {
                    Ok(freed) => self.status(t!("account-freed", size = format_size(freed))),
                    Err(e) => self.error(t!("account-cant-clear-the-cache", error = e.message)),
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
                        self.status(t!("account-cache-trimmed-freed", size = format_size(freed)));
                    }
                    Ok(_) => {}
                    Err(e) => self.error(t!("account-cant-trim-the-cache", error = e.message)),
                }
            }

            BackendCommand::LoadBlocked => self.load_blocked().await,
            BackendCommand::UnblockSender(sender) => {
                let name = self
                    .store
                    .sender_name(sender)
                    .unwrap_or_else(|| t!("account-someone").to_owned());
                match requests.set_sender_blocked(sender, false).await {
                    Ok(()) => self.status(t!("account-unblocked", name = name)),
                    Err(e) => {
                        self.error(t!("account-cant-unblock", name = name, error = e.message))
                    }
                }
                self.load_blocked().await;
            }

            BackendCommand::LoadPrivacy => self.load_privacy().await,
            BackendCommand::SetShowReadDate(show) => {
                if let Err(e) = requests.set_show_read_date(show).await {
                    self.error(t!("account-cant-change-read-time", error = e.message));
                }
                self.load_privacy().await;
            }
            BackendCommand::SetPrivacyRules(setting, rules) => {
                if let Err(e) = requests.set_privacy_rules(setting, &rules).await {
                    self.error(t!(
                        "account-cant-change",
                        setting = setting.label(),
                        error = e.message
                    ));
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
                    self.error(t!(
                        "account-cant-change",
                        setting = option.label().to_lowercase(),
                        error = e.message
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
            #[cfg(feature = "timed-ttl")]
            BackendCommand::MuteChatFor {
                chat_id,
                duration_secs,
            } => {
                match requests.mute_chat_for(chat_id, duration_secs).await {
                    Ok(()) => self.status(t!("ttl-updated")),
                    Err(e) => self.error(t!("ttl-failed", error = e.message)),
                }
                self.changed(true, false);
            }
            #[cfg(feature = "timed-ttl")]
            BackendCommand::SetChatAutoDelete { chat_id, ttl_secs } => {
                match requests.set_chat_auto_delete_time(chat_id, ttl_secs).await {
                    Ok(()) => self.status(t!("ttl-updated")),
                    Err(e) => self.error(t!("ttl-failed", error = e.message)),
                }
            }
            #[cfg(feature = "timed-ttl")]
            BackendCommand::LoadTtlSettings => {
                let default_auto_delete_secs =
                    requests.get_default_auto_delete_time().await.unwrap_or(0);
                let account_ttl_days = requests.get_account_ttl_days().await.unwrap_or(180);
                self.emit(BackendEvent::TtlSettingsLoaded {
                    default_auto_delete_secs,
                    account_ttl_days,
                });
            }
            #[cfg(feature = "timed-ttl")]
            BackendCommand::SetDefaultAutoDelete(ttl_secs) => {
                match requests.set_default_auto_delete_time(ttl_secs).await {
                    Ok(()) => self.status(t!("ttl-updated")),
                    Err(e) => self.error(t!("ttl-failed", error = e.message)),
                }
                let default_auto_delete_secs = requests
                    .get_default_auto_delete_time()
                    .await
                    .unwrap_or(ttl_secs);
                let account_ttl_days = requests.get_account_ttl_days().await.unwrap_or(180);
                self.emit(BackendEvent::TtlSettingsLoaded {
                    default_auto_delete_secs,
                    account_ttl_days,
                });
            }
            #[cfg(feature = "timed-ttl")]
            BackendCommand::SetAccountTtlDays(days) => {
                match requests.set_account_ttl_days(days).await {
                    Ok(()) => self.status(t!("ttl-updated")),
                    Err(e) => self.error(t!("ttl-failed", error = e.message)),
                }
                let default_auto_delete_secs =
                    requests.get_default_auto_delete_time().await.unwrap_or(0);
                let account_ttl_days = requests.get_account_ttl_days().await.unwrap_or(days);
                self.emit(BackendEvent::TtlSettingsLoaded {
                    default_auto_delete_secs,
                    account_ttl_days,
                });
            }
            #[cfg(feature = "timed-ttl")]
            BackendCommand::LoadReadParticipants {
                chat_id,
                message_id,
            } => {
                match requests
                    .get_message_read_participants(chat_id, message_id)
                    .await
                {
                    Ok(participants) => self.emit(BackendEvent::ReadParticipantsLoaded {
                        chat_id,
                        message_id,
                        participants,
                    }),
                    Err(e) => self.error(t!("ttl-failed", error = e.message)),
                }
            }
            #[cfg(feature = "contacts")]
            BackendCommand::LoadContacts => match requests.get_contacts().await {
                Ok(contacts) => self.emit(BackendEvent::ContactsLoaded(contacts)),
                Err(e) => self.error(t!("contacts-failed", error = e.message)),
            },
            #[cfg(feature = "contacts")]
            BackendCommand::AddContact {
                user_id,
                phone,
                first_name,
                last_name,
            } => {
                let name = first_name.clone();
                match requests
                    .add_contact(
                        (user_id != 0).then_some(user_id),
                        phone,
                        first_name,
                        last_name,
                    )
                    .await
                {
                    Ok(()) => {
                        self.status(t!("contacts-added", name = name));
                        if let Ok(contacts) = requests.get_contacts().await {
                            self.emit(BackendEvent::ContactsLoaded(contacts));
                        }
                    }
                    Err(e) => self.error(t!("contacts-failed", error = e.message)),
                }
            }
            #[cfg(feature = "contacts")]
            BackendCommand::DeleteContact(user_id) => {
                match requests.delete_contact(user_id).await {
                    Ok(()) => {
                        self.status(t!("contacts-deleted"));
                        if let Ok(contacts) = requests.get_contacts().await {
                            self.emit(BackendEvent::ContactsLoaded(contacts));
                        }
                    }
                    Err(e) => self.error(t!("contacts-failed", error = e.message)),
                }
            }
            #[cfg(feature = "contacts")]
            BackendCommand::ShareContact { chat_id, contact } => {
                let name = contact.full_name();
                match requests
                    .share_contact(
                        tgrs_core::model::Destination {
                            chat_id,
                            ..Default::default()
                        },
                        contact,
                    )
                    .await
                {
                    Ok(_) => {
                        self.status(t!("contacts-shared", name = name));
                        self.changed(true, true);
                    }
                    Err(e) => self.error(t!("contacts-failed", error = e.message)),
                }
            }
            #[cfg(feature = "scheduled-messages")]
            BackendCommand::SendScheduledMessage {
                chat_id,
                text,
                spec,
            } => {
                match requests
                    .send_scheduled_message(
                        tgrs_core::model::Destination {
                            chat_id,
                            ..Default::default()
                        },
                        text,
                        spec,
                    )
                    .await
                {
                    Ok(_) => self.status(t!("schedule-sent")),
                    Err(e) => self.error(t!("schedule-failed", error = e.message)),
                }
            }
            #[cfg(feature = "scheduled-messages")]
            BackendCommand::LoadScheduledMessages(chat_id) => {
                match requests.get_scheduled_messages(chat_id).await {
                    Ok(messages) => {
                        self.emit(BackendEvent::ScheduledMessagesLoaded { chat_id, messages })
                    }
                    Err(e) => self.error(t!("schedule-failed", error = e.message)),
                }
            }
            #[cfg(feature = "scheduled-messages")]
            BackendCommand::SendScheduledNow {
                chat_id,
                message_ids,
            } => match requests.send_scheduled_now(chat_id, message_ids).await {
                Ok(()) => {
                    self.status(t!("schedule-sent-now"));
                    if let Ok(messages) = requests.get_scheduled_messages(chat_id).await {
                        self.emit(BackendEvent::ScheduledMessagesLoaded { chat_id, messages });
                    }
                    self.changed(true, true);
                }
                Err(e) => self.error(t!("schedule-failed", error = e.message)),
            },
            #[cfg(feature = "scheduled-messages")]
            BackendCommand::DeleteScheduledMessages {
                chat_id,
                message_ids,
            } => match requests
                .delete_scheduled_messages(chat_id, message_ids)
                .await
            {
                Ok(()) => {
                    self.status(t!("schedule-deleted"));
                    if let Ok(messages) = requests.get_scheduled_messages(chat_id).await {
                        self.emit(BackendEvent::ScheduledMessagesLoaded { chat_id, messages });
                    }
                }
                Err(e) => self.error(t!("schedule-failed", error = e.message)),
            },
            #[cfg(feature = "bot-keyboards")]
            BackendCommand::PressBotCallback {
                chat_id,
                message_id,
                data,
            } => {
                match requests
                    .get_bot_callback_answer(chat_id, message_id, data)
                    .await
                {
                    Ok(answer) => self.emit(BackendEvent::BotCallbackAnswered(answer)),
                    Err(e) => self.error(t!("bot-callback-failed", error = e.message)),
                }
            }
            #[cfg(feature = "extended-profile")]
            BackendCommand::LoadWebSessions => match requests.get_web_authorizations().await {
                Ok(list) => self.emit(BackendEvent::WebSessionsLoaded(list)),
                Err(e) => self.error(t!("extended-profile-failed", error = e.message)),
            },
            #[cfg(feature = "extended-profile")]
            BackendCommand::DisconnectWebSession(hash) => {
                match requests.reset_web_authorization(hash).await {
                    Ok(()) => {
                        self.status(t!("web-session-disconnected"));
                        if let Ok(list) = requests.get_web_authorizations().await {
                            self.emit(BackendEvent::WebSessionsLoaded(list));
                        }
                    }
                    Err(e) => self.error(t!("extended-profile-failed", error = e.message)),
                }
            }
            #[cfg(feature = "extended-profile")]
            BackendCommand::DisconnectAllWebSessions => {
                match requests.reset_all_web_authorizations().await {
                    Ok(()) => {
                        self.status(t!("web-sessions-all-disconnected"));
                        self.emit(BackendEvent::WebSessionsLoaded(Vec::new()));
                    }
                    Err(e) => self.error(t!("extended-profile-failed", error = e.message)),
                }
            }
            #[cfg(feature = "extended-profile")]
            BackendCommand::UpdateBirthday(bday) => match requests.update_birthday(bday).await {
                Ok(()) => self.status(t!("extended-profile-updated")),
                Err(e) => self.error(t!("extended-profile-failed", error = e.message)),
            },
            #[cfg(feature = "extended-profile")]
            BackendCommand::UpdatePersonalChannel(channel_id) => {
                match requests.update_personal_channel(channel_id).await {
                    Ok(()) => self.status(t!("extended-profile-updated")),
                    Err(e) => self.error(t!("extended-profile-failed", error = e.message)),
                }
            }
            #[cfg(feature = "extended-profile")]
            BackendCommand::UpdateProfileColor(color_id) => {
                match requests.update_profile_color(color_id).await {
                    Ok(()) => self.status(t!("extended-profile-updated")),
                    Err(e) => self.error(t!("extended-profile-failed", error = e.message)),
                }
            }
            #[cfg(feature = "tdesktop-theme")]
            BackendCommand::LoadCloudThemes => match requests.get_cloud_themes().await {
                Ok(themes) => self.emit(BackendEvent::CloudThemesLoaded(themes)),
                Err(e) => self.error(t!("cloud-theme-failed", error = e.message)),
            },
            #[cfg(feature = "tdesktop-theme")]
            BackendCommand::InstallCloudTheme {
                id,
                access_hash,
                is_dark,
            } => match requests.install_cloud_theme(id, access_hash, is_dark).await {
                Ok(()) => self.status(t!("cloud-theme-installed")),
                Err(e) => self.error(t!("cloud-theme-failed", error = e.message)),
            },
            #[cfg(feature = "tdesktop-theme")]
            BackendCommand::CreateCloudTheme(draft) => {
                match requests.create_cloud_theme(draft).await {
                    Ok(created) => {
                        self.status(t!("cloud-theme-created", title = created.title));
                        if let Ok(themes) = requests.get_cloud_themes().await {
                            self.emit(BackendEvent::CloudThemesLoaded(themes));
                        }
                    }
                    Err(e) => self.error(t!("cloud-theme-failed", error = e.message)),
                }
            }
            #[cfg(feature = "tdesktop-theme")]
            BackendCommand::UpdateCloudTheme {
                id,
                access_hash,
                draft,
            } => match requests.update_cloud_theme(id, access_hash, draft).await {
                Ok(updated) => {
                    self.status(t!("cloud-theme-updated", title = updated.title));
                    if let Ok(themes) = requests.get_cloud_themes().await {
                        self.emit(BackendEvent::CloudThemesLoaded(themes));
                    }
                }
                Err(e) => self.error(t!("cloud-theme-failed", error = e.message)),
            },
            #[cfg(feature = "tdesktop-theme")]
            BackendCommand::SaveCloudTheme {
                id,
                access_hash,
                unsave,
            } => match requests.save_cloud_theme(id, access_hash, unsave).await {
                Ok(()) => {
                    self.status(if unsave {
                        t!("cloud-theme-unsaved")
                    } else {
                        t!("cloud-theme-saved")
                    });
                    if let Ok(themes) = requests.get_cloud_themes().await {
                        self.emit(BackendEvent::CloudThemesLoaded(themes));
                    }
                }
                Err(e) => self.error(t!("cloud-theme-failed", error = e.message)),
            },
            #[cfg(feature = "tdesktop-theme")]
            BackendCommand::ImportTdesktopTheme(path_str) => {
                let dirs = crate::platform::dirs::BaseDirs::from_lookup(&|k| std::env::var_os(k));
                let expanded = dirs.as_ref().map_or_else(
                    || std::path::PathBuf::from(&path_str),
                    |d| crate::utils::expand_tilde(std::path::Path::new(&path_str), &d.home),
                );
                let out_dir = dirs
                    .as_ref()
                    .map(|d| d.config_home.join("tgrs"))
                    .unwrap_or_else(|| self.config.download_dir.clone());
                match std::fs::read(&expanded).and_then(|bytes| {
                    std::fs::create_dir_all(&out_dir)?;
                    let (toml, _) =
                        tgrs_tdesktop_theme::convert::import_tdesktop_bytes(&bytes, Some(&out_dir))
                            .map_err(|e| std::io::Error::other(e.to_string()))?;
                    let target = out_dir.join(crate::theme::FILE_NAME);
                    std::fs::write(&target, toml)?;
                    Ok(target)
                }) {
                    Ok(target) => self.status(t!(
                        "cloud-theme-imported",
                        path = target.display().to_string()
                    )),
                    Err(e) => self.error(t!("cloud-theme-failed", error = e.to_string())),
                }
            }
            #[cfg(feature = "tdesktop-theme")]
            BackendCommand::ExportTdesktopTheme => {
                let cfg_dir =
                    crate::platform::dirs::BaseDirs::from_lookup(&|k| std::env::var_os(k))
                        .map(|d| d.config_home.join("tgrs"))
                        .unwrap_or_else(|| self.config.download_dir.clone());
                let src = cfg_dir.join(crate::theme::FILE_NAME);
                let toml_text = std::fs::read_to_string(&src).unwrap_or_default();
                let out_path = self
                    .config
                    .download_dir
                    .join("tgrs-exported.tdesktop-theme");
                match tgrs_tdesktop_theme::convert::export_theme_toml_to_tdesktop_zip(
                    &toml_text, None,
                )
                .map_err(|e| std::io::Error::other(e.to_string()))
                .and_then(|bytes| {
                    std::fs::create_dir_all(&self.config.download_dir)?;
                    std::fs::write(&out_path, bytes)?;
                    Ok(())
                }) {
                    Ok(()) => self.status(t!(
                        "cloud-theme-exported",
                        path = out_path.display().to_string()
                    )),
                    Err(e) => self.error(t!("cloud-theme-failed", error = e.to_string())),
                }
            }
            other => tracing::error!("no request for {other:?}"),
        }
    }
}
