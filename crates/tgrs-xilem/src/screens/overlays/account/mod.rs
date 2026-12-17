//! Profile, edit profile, sessions, storage, blocked users, privacy, notifications, and find-chat overlays.

use tgrs_core::model::{NotificationOption, NotificationTarget, ProfileChange};
use tgrs_xilem_ui::{
    atoms::{button::chip_button, label::muted_label},
    molecules::action_row::action_row,
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{layout::Length, properties::types::CrossAxisAlignment},
    style::Style,
    view::{FlexExt, flex_col, flex_row, label, text_input},
};

use crate::state::{ActiveOverlay, AppState, GuiCommand, NOTIFICATION_SCOPES};

pub fn profile_body(
    state: &AppState,
    chat_id: i64,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let profile = state.store.profile(chat_id);
    let my_edit = state.store.my_profile_edit();
    let info = match profile {
        Some(p) => {
            let mut lines = vec![p.name.clone()];
            for (k, v) in p.fields() {
                lines.push(format!("{k}: {v}"));
            }
            lines.join("\n")
        }
        None => "Loading profile…".to_owned(),
    };

    flex_col((
        label(info)
            .text_size(theme.typography.body)
            .color(theme.palette.text_primary),
        my_edit.map(|me| {
            chip_button(
                "Edit my profile".to_owned(),
                true,
                theme,
                move |s: &mut AppState| {
                    s.overlay = ActiveOverlay::EditProfile {
                        first_name: me.first_name.clone(),
                        last_name: me.last_name.clone(),
                        bio: me.bio.clone(),
                        username: me.username.clone(),
                    };
                },
            )
        }),
    ))
    .gap(Length::px(theme.spacing.md))
}

pub fn edit_profile_body(
    first_name: String,
    last_name: String,
    bio: String,
    username: String,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let f1 = first_name.clone();
    let l1 = last_name.clone();
    let b1 = bio.clone();
    let u1 = username.clone();

    flex_col((
        muted_label("First name".to_owned(), theme),
        text_input(first_name, |s: &mut AppState, val| {
            if let ActiveOverlay::EditProfile {
                ref mut first_name, ..
            } = s.overlay
            {
                *first_name = val;
            }
        }),
        muted_label("Last name".to_owned(), theme),
        text_input(last_name, |s: &mut AppState, val| {
            if let ActiveOverlay::EditProfile {
                ref mut last_name, ..
            } = s.overlay
            {
                *last_name = val;
            }
        }),
        chip_button(
            "Save name".to_owned(),
            true,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::ChangeProfile(ProfileChange::Name {
                    first_name: f1.clone(),
                    last_name: l1.clone(),
                }));
            },
        ),
        muted_label("Bio".to_owned(), theme),
        text_input(bio, |s: &mut AppState, val| {
            if let ActiveOverlay::EditProfile { ref mut bio, .. } = s.overlay {
                *bio = val;
            }
        }),
        chip_button(
            "Save bio".to_owned(),
            false,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::ChangeProfile(ProfileChange::Bio(b1.clone())));
            },
        ),
        muted_label("Username".to_owned(), theme),
        text_input(username, |s: &mut AppState, val| {
            if let ActiveOverlay::EditProfile {
                ref mut username, ..
            } = s.overlay
            {
                *username = val;
            }
        }),
        chip_button(
            "Save username".to_owned(),
            false,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::ChangeProfile(ProfileChange::Username(
                    u1.clone(),
                )));
            },
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(theme.spacing.xs))
}

pub fn sessions_body(
    sessions: Vec<tgrs_core::model::SessionEntry>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let rows: Vec<_> = sessions
        .into_iter()
        .map(|sess| {
            let id = sess.id;
            let title = if sess.is_current {
                format!("{} (current)", sess.application)
            } else {
                sess.application
            };
            let sub = format!("{} · {}", sess.device, sess.location);
            let confirm_btn = sess.is_unconfirmed.then(|| {
                chip_button(
                    "Confirm".to_owned(),
                    true,
                    theme,
                    move |s: &mut AppState| {
                        s.send(GuiCommand::ConfirmSession(id));
                    },
                )
            });
            let term_btn = (!sess.is_current).then(|| {
                chip_button(
                    "Terminate".to_owned(),
                    false,
                    theme,
                    move |s: &mut AppState| {
                        s.send(GuiCommand::TerminateSession(id));
                    },
                )
            });
            flex_row((
                flex_col((
                    label(title)
                        .text_size(theme.typography.body)
                        .color(theme.palette.text_primary),
                    muted_label(sub, theme),
                ))
                .cross_axis_alignment(CrossAxisAlignment::Start)
                .flex(1.0),
                confirm_btn,
                term_btn,
            ))
            .gap(Length::px(theme.spacing.xs))
        })
        .collect();

    flex_col((
        chip_button(
            "Terminate all other sessions".to_owned(),
            false,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::TerminateOtherSessions);
            },
        ),
        flex_col(rows).gap(Length::px(theme.spacing.sm)),
    ))
    .gap(Length::px(theme.spacing.md))
}

pub fn storage_body(
    usage: Option<tgrs_core::model::StorageUsage>,
    theme: Theme,
) -> Box<xilem::AnyWidgetView<AppState>> {
    let Some(usage) = usage else {
        return flex_col((muted_label("Loading storage usage…".to_owned(), theme),))
            .gap(Length::px(theme.spacing.sm))
            .boxed();
    };
    let summary = usage.summary();
    let rows: Vec<_> = usage
        .chats
        .into_iter()
        .map(|c| {
            let cid = c.chat_id;
            let name = c.name();
            let sub = c.summary();
            action_row(name, Some(sub), theme, move |s: &mut AppState| {
                s.send(GuiCommand::ClearCache(Some(cid)));
            })
        })
        .collect();

    flex_col((
        label(summary)
            .text_size(theme.typography.body)
            .color(theme.palette.text_primary),
        chip_button(
            "Clear all cache".to_owned(),
            true,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::ClearCache(None));
            },
        ),
        flex_col(rows).gap(Length::px(theme.spacing.xs)),
    ))
    .gap(Length::px(theme.spacing.sm))
    .boxed()
}

pub fn blocked_body(
    blocked: Vec<tgrs_core::model::BlockedSender>,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let rows: Vec<_> = blocked
        .into_iter()
        .map(|b| {
            let name = b.name.clone();
            action_row(
                name,
                Some("Click to unblock".to_owned()),
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::UnblockSender(b.clone()));
                },
            )
        })
        .collect();
    flex_col(rows).gap(Length::px(theme.spacing.xs))
}

pub fn privacy_body(
    settings: Option<tgrs_core::model::PrivacySettings>,
    theme: Theme,
) -> Box<xilem::AnyWidgetView<AppState>> {
    let Some(ps) = settings else {
        return flex_col((muted_label("Loading privacy settings…".to_owned(), theme),))
            .gap(Length::px(theme.spacing.xs))
            .boxed();
    };
    let show_read = ps.show_read_date;
    let rows: Vec<_> = ps
        .rules
        .into_iter()
        .map(|(setting, current)| {
            let mut next = current.clone();
            next.audience = current.audience.next(setting.audiences());
            let summary = current.summary();
            action_row(
                setting.label().to_owned(),
                Some(format!("{summary} (click to cycle)")),
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::SetPrivacyRules(setting, next.clone()));
                },
            )
        })
        .collect();

    flex_col((
        action_row(
            format!("Show read date: {}", if show_read { "On" } else { "Off" }),
            Some("Click to toggle".to_owned()),
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::SetShowReadDate(!show_read));
            },
        ),
        flex_col(rows).gap(Length::px(theme.spacing.xs)),
    ))
    .gap(Length::px(theme.spacing.sm))
    .boxed()
}

pub fn notification_settings_body(
    settings: Option<tgrs_core::model::NotificationSettings>,
    theme: Theme,
) -> Box<xilem::AnyWidgetView<AppState>> {
    let Some(ns) = settings else {
        return flex_col((muted_label(
            "Loading notification settings…".to_owned(),
            theme,
        ),))
        .gap(Length::px(theme.spacing.xs))
        .boxed();
    };

    let scope_rows: Vec<_> = NOTIFICATION_SCOPES
        .into_iter()
        .filter_map(|scope| {
            let sc = ns.scope(scope)?;
            let alerts = sc.alerts;
            let preview = sc.preview;
            let target = NotificationTarget::Scope(scope);
            Some(action_row(
                format!("{} chats", scope.label()),
                Some(format!(
                    "Alerts: {} · Preview: {} (click to toggle alerts)",
                    if alerts { "On" } else { "Off" },
                    if preview { "On" } else { "Off" }
                )),
                theme,
                move |s: &mut AppState| {
                    s.send(GuiCommand::SetNotificationOption(
                        target,
                        NotificationOption::Alerts,
                        !alerts,
                    ));
                },
            ))
        })
        .collect();

    flex_col(scope_rows)
        .gap(Length::px(theme.spacing.xs))
        .boxed()
}

pub fn find_chat_body(query: String, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let q_submit = query.clone();
    flex_col((
        text_input(query, |s: &mut AppState, val| {
            if let ActiveOverlay::FindChat { ref mut query } = s.overlay {
                *query = val;
            }
        })
        .placeholder("@username")
        .on_enter(|s: &mut AppState, val| {
            let clean = val.trim().trim_start_matches('@').to_owned();
            if !clean.is_empty() {
                s.send(GuiCommand::FindPublicChat(clean));
                s.overlay = ActiveOverlay::None;
            }
        }),
        chip_button(
            "Open chat".to_owned(),
            true,
            theme,
            move |s: &mut AppState| {
                let clean = q_submit.trim().trim_start_matches('@').to_owned();
                if !clean.is_empty() {
                    s.send(GuiCommand::FindPublicChat(clean));
                    s.overlay = ActiveOverlay::None;
                }
            },
        ),
    ))
    .gap(Length::px(theme.spacing.sm))
}
