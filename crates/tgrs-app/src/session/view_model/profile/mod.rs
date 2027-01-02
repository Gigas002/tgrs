//! A profile in sections (`[panels.info] profile = "sections"`): a cover with what there is to
//! do, the fields, how many media there are of each kind, and the members.

use tgrs_core::model::{ChatCommand, ChatKind, Profile, SharedMediaFilter};
use tgrs_i18n::t;

use super::drawer::{DrawerRow, MemberVm, ProfileHeaderVm};
use crate::{
    bridge::BackendCommand,
    session::{Action, ChatOp, Open, Session, overlay::Overlay},
    theme::panels::InfoProfile,
};
use tgrs_assets::Icon;

#[cfg(test)]
mod tests;

/// The kinds of media in the order they are listed in.
const MEDIA: [(SharedMediaFilter, Icon); 7] = [
    (SharedMediaFilter::Photos, Icon::Photo),
    (SharedMediaFilter::Videos, Icon::Video),
    (SharedMediaFilter::Files, Icon::File),
    (SharedMediaFilter::Music, Icon::Music),
    (SharedMediaFilter::Links, Icon::Link),
    (SharedMediaFilter::Voice, Icon::Voice),
    (SharedMediaFilter::Gifs, Icon::Gif),
];

/// A button of the cover.
#[derive(Debug, Clone)]
pub struct CoverButtonVm {
    /// Its icon.
    pub icon: Icon,
    /// The word under it.
    pub label: String,
    /// What it does.
    pub action: Action,
}

/// Something to know about a chat.
#[derive(Debug, Clone)]
pub struct FieldVm {
    /// It itself.
    pub value: String,
    /// What it is.
    pub label: String,
    /// What a click does, if anything.
    pub action: Option<Action>,
    /// What the button for the QR code does, if it has one.
    pub qr: Option<Action>,
}

/// A profile in sections as drawn; an empty section isn't there.
#[derive(Debug, Clone)]
pub struct ProfileVm {
    /// The picture, the name and the status.
    pub header: ProfileHeaderVm,
    /// What there is to do.
    pub buttons: Vec<CoverButtonVm>,
    /// What is known.
    pub fields: Vec<FieldVm>,
    /// How many media there are of each kind; a click shows them.
    pub media: Vec<DrawerRow>,
    /// What else there is to do.
    pub options: Vec<DrawerRow>,
    /// Who is in it.
    pub members: Option<MembersVm>,
}

/// The members of a group.
#[derive(Debug, Clone)]
pub struct MembersVm {
    /// The icon over them.
    pub icon: Icon,
    /// How many there are, in words.
    pub count: String,
    /// Some of them.
    pub shown: Vec<MemberVm>,
}

/// How many messages of the kind `filter` there are, in words.
fn media_count(filter: SharedMediaFilter, count: i32) -> String {
    match filter {
        SharedMediaFilter::Photos => t!("profile-count-photos", count = count),
        SharedMediaFilter::Videos => t!("profile-count-videos", count = count),
        SharedMediaFilter::Files => t!("profile-count-files", count = count),
        SharedMediaFilter::Links => t!("profile-count-links", count = count),
        SharedMediaFilter::Music => t!("profile-count-music", count = count),
        SharedMediaFilter::Voice => t!("profile-count-voice", count = count),
        SharedMediaFilter::Gifs => t!("profile-count-gifs", count = count),
    }
}

impl Session {
    /// The open profile, where it is in sections and none of its media are shown instead.
    pub fn profile_page_vm(&self) -> Option<ProfileVm> {
        if self.config.profile != InfoProfile::Sections {
            return None;
        }
        let Overlay::Profile {
            chat_id,
            counts,
            media: false,
            ..
        } = &self.overlay
        else {
            return None;
        };
        let chat_id = *chat_id;
        // What the two ways to show it have in common
        let whole = self.profile_vm(chat_id, SharedMediaFilter::Photos, &[], false);
        let profile = self.profile_of(chat_id);
        let mut media: Vec<_> = MEDIA
            .into_iter()
            .filter_map(|(filter, icon)| {
                let of = counts
                    .iter()
                    .find(|(of, count)| *of == filter && *count > 0);
                let show = Action::SetProfileTab(filter);
                let row = |(_, count): &(_, i32)| media_count(filter, *count);
                of.map(|of| DrawerRow::with_icon(icon, row(of), "", Some(show)))
            })
            .collect();
        let mut options = self.profile_options(chat_id);
        for row in media.iter_mut().chain(&mut options) {
            row.icon = row.icon.map(|icon| self.icon(icon));
        }
        let header = whole.profile.unwrap_or_default();
        let members = whole.members.map(|(count, shown)| {
            // There may be more than those that are shown
            let all = Some(header.status.to_uppercase()).filter(|all| !all.is_empty());
            MembersVm {
                icon: self.icon(Icon::Members),
                count: all.unwrap_or(count),
                shown,
            }
        });
        Some(ProfileVm {
            buttons: self.cover_buttons(chat_id),
            fields: profile
                .map(|profile| self.profile_fields(profile))
                .unwrap_or_default(),
            header,
            media,
            options,
            members,
        })
    }

    fn profile_of(&self, chat_id: i64) -> Option<Profile> {
        let tz = self.clock.time_zone();
        self.store.profile(chat_id, self.today(), &tz)
    }

    fn cover_buttons(&self, chat_id: i64) -> Vec<CoverButtonVm> {
        let button = |icon, label: &str, action| CoverButtonVm {
            icon: self.icon(icon),
            label: label.to_owned(),
            action,
        };
        if chat_id == self.store.me() {
            let edit = Action::Open(Open::EditProfile);
            return vec![button(Icon::Edit, t!("profile-edit-info"), edit)];
        }
        let state = self.store.chat_state(chat_id).unwrap_or_default();
        let grouped = matches!(state.kind, ChatKind::Group | ChatKind::Channel);
        let mut buttons = Vec::new();
        if !grouped {
            let open = Action::OpenChat(chat_id);
            buttons.push(button(Icon::Chat, t!("profile-message"), open));
        }
        let mute = Action::Chat(ChatOp::Run(ChatCommand::ToggleMute), chat_id);
        buttons.push(if state.is_muted {
            button(Icon::Bell, t!("drawer-unmute"), mute)
        } else {
            button(Icon::BellOff, t!("drawer-mute"), mute)
        });
        if grouped && ChatCommand::Remove.unavailable(&state).is_none() {
            let leave = Self::chat_command(chat_id, ChatCommand::Remove);
            let label = match &leave {
                Action::Confirm { key, .. } if self.is_armed(key) => t!("profile-once-more"),
                _ => t!("profile-leave"),
            };
            buttons.push(button(Icon::Leave, label, leave));
        }
        buttons
    }

    fn profile_fields(&self, profile: Profile) -> Vec<FieldVm> {
        let copy = |text: String| Some(Action::Command(BackendCommand::CopyText(text)));
        let field = |value: String, label: &str| FieldVm {
            value,
            label: label.to_owned(),
            action: None,
            qr: None,
        };
        let grouped = matches!(profile.kind, ChatKind::Group | ChatKind::Channel);
        let mut names = profile.usernames.iter();
        let username = names.next().map(|name| {
            let link = format!("https://t.me/{name}");
            let (value, label) = if grouped {
                (link.clone(), t!("profile-link"))
            } else {
                (format!("@{name}"), t!("profile-username"))
            };
            let others: Vec<_> = names.map(|name| format!("@{name}")).collect();
            let label = if others.is_empty() {
                label.to_owned()
            } else {
                t!("profile-also", label = label, others = others.join(", "))
            };
            FieldVm {
                value,
                label,
                action: copy(link),
                #[cfg(feature = "extended-profile")]
                qr: Some(Action::Open(Open::ProfileQr(profile.chat_id))),
                #[cfg(not(feature = "extended-profile"))]
                qr: None,
            }
        });
        let about = match profile.kind {
            ChatKind::Bot | ChatKind::Group | ChatKind::Channel => t!("profile-description"),
            _ => t!("profile-bio"),
        };
        let about = Some(profile.bio)
            .filter(|text| !text.is_empty())
            .map(|text| field(text, about));
        let phone = Some(profile.phone_number).filter(|number| !number.is_empty());
        let phone = phone.map(|number| {
            let number = format!("+{number}");
            #[cfg(feature = "extended-profile")]
            if self.hide_phone_number {
                return field("••• ••• ••••".to_owned(), t!("profile-mobile"));
            }
            FieldVm {
                action: copy(number.clone()),
                ..field(number, t!("profile-mobile"))
            }
        });
        let birthday = profile
            .birthdate
            .map(|day| field(day, t!("profile-birthday")));
        let id = (!self.config.hide_ids).then(|| {
            let id = profile.id.to_string();
            FieldVm {
                action: copy(id.clone()),
                ..field(id, t!("profile-id"))
            }
        });
        let fields = if grouped {
            [username, about, None, None, id]
        } else {
            [phone, about, username, birthday, id]
        };
        fields.into_iter().flatten().collect()
    }

    fn profile_options(&self, chat_id: i64) -> Vec<DrawerRow> {
        if chat_id == self.store.me() {
            return Vec::new();
        }
        let mut options = vec![DrawerRow::with_icon(
            Icon::Bell,
            t!("drawer-notifications"),
            "",
            Some(Action::Open(Open::NotificationSettings(Some(chat_id)))),
        )];
        let state = self.store.chat_state(chat_id).unwrap_or_default();
        for command in [ChatCommand::Report, ChatCommand::ToggleBlock] {
            // A person is blocked, a group or a channel reported
            let person = !matches!(state.kind, ChatKind::Group | ChatKind::Channel);
            let fits = person == (command == ChatCommand::ToggleBlock);
            if fits && command.unavailable(&state).is_none() {
                options.push(DrawerRow {
                    danger: true,
                    ..DrawerRow::with_icon(
                        super::menu::chat_command_icon(command, &state),
                        super::menu::capitalized(command.label(&state)),
                        "",
                        Some(Self::chat_command(chat_id, command)),
                    )
                });
            }
        }
        options
    }
}
