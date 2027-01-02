//! The open overlay as one generic drawer: a title, maybe a text box, tabs, a profile
//! header, lines of text, clickable rows, a grid of pictures and a members list. Every
//! frontend draws any overlay with the same few widgets; what a click does is the
//! [`Action`] the row carries.

use std::path::{Path, PathBuf};
use tgrs_i18n::t;

use tgrs_core::model::{
    ChatCommand, ChatFolderFilter, Exception, MediaKind, MessageEntry, NotificationOption,
    NotificationTarget, PrivacyRules, PrivacySetting, ProfileField, SharedMediaFilter,
    TransferPurpose, TransferState, format_size,
};

use super::{amounts, initials};
use tgrs_assets::Icon;

use crate::{
    bridge::{BackendCommand, OwnFile},
    photo::can_send_as_photo,
    qr::Qr,
    session::{
        Action, ChatOp, MessageOp, Open, Session,
        overlay::{Lookup, Overlay, ReportStage, Search, SettingsPage},
        sidebar::filter_chats,
    },
    theme::menus::Main,
};

/// Shared media shown before `Load more` appears.
const SHARED_MEDIA_PAGE: usize = 50;
/// Chats offered by the forward picker.
const FORWARD_CHATS: usize = 50;
/// File names listed by the send prompt.
const SEND_FILES_LISTED: usize = 6;
/// Telegram's answers to the usual questions.
const FAQ: &str = "https://telegram.org/faq";

/// The keyboard and mouse reference.
pub fn shortcuts() -> [&'static str; 25] {
    [
        t!("shortcut-send"),
        t!("shortcut-bold"),
        t!("shortcut-strike"),
        t!("shortcut-format-link"),
        t!("shortcut-paste"),
        t!("shortcut-drop"),
        t!("shortcut-edit-last"),
        t!("shortcut-copy"),
        t!("shortcut-find"),
        t!("shortcut-chats"),
        t!("shortcut-next-chat"),
        t!("shortcut-mru-chat"),
        t!("shortcut-edge-chat"),
        t!("shortcut-next-folder"),
        t!("shortcut-open-pinned"),
        t!("shortcut-mark-read"),
        t!("shortcut-quit"),
        t!("shortcut-close"),
        t!("shortcut-select-text"),
        t!("shortcut-reply"),
        t!("shortcut-jump"),
        t!("shortcut-menu"),
        t!("shortcut-select"),
        t!("shortcut-inline-bot"),
        t!("shortcut-config"),
    ]
}

/// A clickable row.
#[derive(Debug, Clone)]
pub struct DrawerRow {
    /// The main line.
    pub title: String,
    /// The second line; may be empty.
    pub subtitle: String,
    /// What a click does; `None`: not clickable.
    pub action: Option<Action>,
    /// Drawn before the title: a checkbox, the state of a download.
    pub icon: Option<Icon>,
    /// More actions, as small buttons (`Cancel` on a download).
    pub sides: Vec<DrawerTab>,
    /// It is the first of another kind than those before it.
    pub divided: bool,
    /// Its subtitle only explains it, and is left out where each has one line.
    pub explained: bool,
    /// What it is set to, for where it has one line.
    pub value: String,
    /// Whether what it turns on and off is on.
    pub on: Option<bool>,
    /// It ends something.
    pub danger: bool,
}

impl DrawerRow {
    fn new(title: impl Into<String>, subtitle: impl Into<String>, action: Option<Action>) -> Self {
        Self {
            title: title.into(),
            subtitle: subtitle.into(),
            action,
            icon: None,
            sides: Vec::new(),
            divided: false,
            explained: false,
            value: String::new(),
            on: None,
            danger: false,
        }
    }

    /// Something to do; the subtitle explains it.
    fn option(
        title: impl Into<String>,
        subtitle: impl Into<String>,
        action: Option<Action>,
    ) -> Self {
        Self {
            explained: true,
            ..Self::new(title, subtitle, action)
        }
    }

    pub(super) fn with_icon(
        icon: Icon,
        title: impl Into<String>,
        subtitle: impl Into<String>,
        action: Option<Action>,
    ) -> Self {
        Self {
            icon: Some(icon),
            ..Self::option(title, subtitle, action)
        }
    }

    /// Something to turn on and off.
    fn toggle(
        title: impl Into<String>,
        subtitle: impl Into<String>,
        on: bool,
        action: Action,
    ) -> Self {
        Self {
            on: Some(on),
            ..Self::choice(title, subtitle, on, action)
        }
    }

    /// One of several of which one is chosen.
    fn choice(
        title: impl Into<String>,
        subtitle: impl Into<String>,
        checked: bool,
        action: Action,
    ) -> Self {
        Self {
            icon: Some(if checked {
                Icon::CheckboxOn
            } else {
                Icon::CheckboxOff
            }),
            ..Self::option(title, subtitle, Some(action))
        }
    }

    /// What it is set to, which its subtitle says too.
    fn valued(self, value: impl Into<String>) -> Self {
        Self {
            value: value.into(),
            ..self
        }
    }
}

fn found<T>(results: &Search<T>) -> &[T] {
    match results {
        Search::Found(found) => found,
        Search::Typing | Search::Searching => &[],
    }
}

/// What a search says instead of results.
fn search_notice<T>(results: &Search<T>) -> Option<String> {
    let notice = match results {
        Search::Searching => t!("drawer-searching"),
        Search::Found(found) if found.is_empty() => t!("drawer-nothing-found"),
        Search::Typing | Search::Found(_) => return None,
    };
    Some(notice.to_owned())
}

/// What a download's row starts with.
pub fn transfer_icon(state: &TransferState) -> Icon {
    match state {
        TransferState::Downloading => Icon::Download,
        TransferState::Paused => Icon::Pause,
        TransferState::Done => Icon::Check,
        TransferState::Cancelled | TransferState::Failed(_) => Icon::Close,
    }
}

/// A tab or a chip.
#[derive(Debug, Clone)]
pub struct DrawerTab {
    /// Its name.
    pub label: String,
    /// It is the one shown.
    pub active: bool,
    /// What a click does.
    pub action: Action,
}

/// A picture of a grid.
#[derive(Debug, Clone)]
pub struct DrawerTile {
    /// The downloaded picture.
    pub image: Option<PathBuf>,
    /// What is shown without a picture.
    pub label: String,
    /// What a click does.
    pub action: Option<Action>,
}

/// A member of a group.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberVm {
    /// The user.
    pub user_id: i64,
    /// Their name.
    pub name: String,
    /// Their initials.
    pub initials: String,
    /// Their status; may be empty.
    pub status: String,
    /// They are online.
    pub online: bool,
    /// `admin`, `owner`...
    pub role: Option<String>,
}

/// The header of a profile.
#[derive(Debug, Clone, Default)]
pub struct ProfileHeaderVm {
    /// The chat.
    pub chat_id: i64,
    /// Its name.
    pub name: String,
    /// The initials for the avatar placeholder.
    pub initials: String,
    /// The downloaded avatar.
    pub avatar: Option<PathBuf>,
    /// Online status or member count; may be empty.
    pub status: String,
    /// Username, phone, bio, birthday...: label and value, the empty ones left out.
    pub fields: Vec<(&'static str, String)>,
    /// Quick actions: open the chat, mute, pin, archive, edit my profile.
    pub buttons: Vec<DrawerTab>,
}

/// The user on top of Settings.
#[derive(Debug, Clone)]
pub struct MeVm {
    /// Their picture and name.
    pub profile: ProfileHeaderVm,
    /// Their phone number; may be empty.
    pub phone: String,
    /// Their user name; may be empty.
    pub username: String,
    /// What the button for their QR code does.
    pub qr: Option<Action>,
}

/// A text box of the drawer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrawerInput {
    /// The placeholder.
    pub placeholder: &'static str,
    /// What Enter does, under the box; may be empty.
    pub hint: &'static str,
}

/// The open overlay as drawn.
#[derive(Debug, Clone)]
pub struct DrawerVm {
    /// The heading.
    pub title: String,
    /// A line under the heading; may be empty.
    pub subtitle: String,
    /// Action for a Back button in the header (e.g. from a Settings sub-page to Settings).
    pub back: Option<Action>,
    /// The user on top of Settings, for where each setting has one line.
    pub me: Option<MeVm>,
    /// The profile header.
    pub profile: Option<ProfileHeaderVm>,
    /// Tabs or chips (profile fields, shared-media tabs).
    pub tabs: Vec<DrawerTab>,
    /// The text box.
    pub input: Option<DrawerInput>,
    /// `Loading…`, `No … yet`.
    pub notice: Option<String>,
    /// Lines of text (the shortcuts, the files to send).
    pub lines: Vec<String>,
    /// A QR code, above everything else.
    pub qr: Option<Qr>,
    /// What is done to the whole list, above it (`Clear finished`).
    pub bulk: Option<DrawerRow>,
    /// The rows.
    pub rows: Vec<DrawerRow>,
    /// A grid of pictures (photos, videos, GIFs).
    pub grid: Vec<DrawerTile>,
    /// The row after the list (`Load more`).
    pub footer: Option<DrawerRow>,
    /// `MEMBERS · N` and the members.
    pub members: Option<(String, Vec<MemberVm>)>,
}

impl DrawerVm {
    fn titled(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: String::new(),
            back: None,
            me: None,
            profile: None,
            tabs: Vec::new(),
            input: None,
            notice: None,
            lines: Vec::new(),
            qr: None,
            bulk: None,
            rows: Vec::new(),
            grid: Vec::new(),
            footer: None,
            members: None,
        }
    }
}

/// `On` or `Off`.
fn on_off(on: bool) -> &'static str {
    if on {
        t!("drawer-on")
    } else {
        t!("drawer-off")
    }
}

fn notification_row(
    whose: &str,
    target: NotificationTarget,
    option: NotificationOption,
    on: bool,
    chat_id: Option<i64>,
) -> DrawerRow {
    DrawerRow::toggle(
        format!("{whose} · {}", option.label()),
        on_off(on),
        on,
        Action::Command(BackendCommand::SetNotificationOption {
            target,
            option,
            value: Some(!on),
            chat_id,
        }),
    )
}

/// A row's small button.
fn side(label: impl Into<String>, action: Action) -> DrawerTab {
    DrawerTab {
        label: label.into(),
        active: false,
        action,
    }
}

fn cmd(c: BackendCommand) -> Option<Action> {
    Some(Action::Command(c))
}

fn jump(message_id: i64) -> Option<Action> {
    Some(Action::JumpTo {
        message_id,
        from: None,
    })
}

/// Whether a person is an exception to a privacy setting: always, never or neither.
fn exceptions(
    setting: PrivacySetting,
    rules: &PrivacyRules,
    user_id: i64,
    name: &str,
) -> Vec<DrawerTab> {
    [
        (Some(Exception::Always), t!("drawer-always", name = name)),
        (Some(Exception::Never), t!("drawer-never", name = name)),
        (None, t!("drawer-no-exception").to_owned()),
    ]
    .into_iter()
    .map(|(exception, label)| {
        let mut next = rules.clone();
        next.set_exception(user_id, exception);
        DrawerTab {
            active: rules.exception(user_id) == exception,
            ..side(
                label,
                Action::Command(BackendCommand::SetPrivacyRules(setting, next)),
            )
        }
    })
    .collect()
}

impl Session {
    /// The open chat's person, unless it's the user.
    fn open_chat_person(&self) -> Option<(i64, String)> {
        let user = self.store.chat_user(self.open_chat_id())?;
        (user.id != self.store.me()).then_some((user.id, user.first_name))
    }

    /// `row`, whose click only runs its action when repeated: it can't be undone.
    fn confirmed(&self, key: &str, row: DrawerRow) -> DrawerRow {
        let armed = self.is_armed(key);
        let ask = || t!("drawer-once-more-to-confirm").to_owned();
        DrawerRow {
            value: if armed { ask() } else { row.value },
            subtitle: if armed { ask() } else { row.subtitle },
            action: row.action.map(|action| Action::Confirm {
                key: key.to_owned(),
                action: Box::new(action),
            }),
            ..row
        }
    }

    /// The open overlay as drawn; `None` when no overlay is open.
    pub fn drawer_vm(&self) -> Option<DrawerVm> {
        let mut vm = self.overlay_vm()?;
        for row in vm.bulk.iter_mut().chain(&mut vm.rows) {
            row.icon = row.icon.map(|icon| self.icon(icon));
        }
        Some(vm)
    }

    fn overlay_vm(&self) -> Option<DrawerVm> {
        Some(match &self.overlay {
            Overlay::None => return None,
            Overlay::MainMenu => self.main_menu_page(),
            Overlay::Settings(page) => self.settings_vm(*page),
            Overlay::Report {
                message_ids, stage, ..
            } => {
                let mut d = DrawerVm::titled(t!("drawer-report"));
                if !message_ids.is_empty() {
                    d.subtitle = t!("drawer-report-hint").to_owned();
                }
                match stage {
                    ReportStage::Sending => {
                        d.notice = Some(t!("drawer-waiting-for-telegram").to_owned())
                    }
                    ReportStage::Failed(why) => d.notice = Some(why.clone()),
                    ReportStage::Choose { title, options } => {
                        d.subtitle.clone_from(title);
                        d.rows = options
                            .iter()
                            .map(|o| {
                                DrawerRow::new(
                                    o.text.clone(),
                                    "",
                                    Some(Action::PickReportOption(o.id.clone())),
                                )
                            })
                            .collect();
                    }
                    ReportStage::Write { optional, .. } => {
                        d.input = Some(DrawerInput {
                            placeholder: if *optional {
                                t!("drawer-what-is-wrong-optional")
                            } else {
                                t!("drawer-what-is-wrong")
                            },
                            hint: "",
                        });
                        d.rows.push(DrawerRow::new(
                            t!("drawer-send-the-report"),
                            "",
                            Some(Action::SubmitOverlay),
                        ));
                    }
                }
                d
            }
            Overlay::ReactionPicker {
                message_id, emojis, ..
            } => {
                let own = self.own_reactions(*message_id);
                let mut d = DrawerVm::titled(t!("drawer-reactions"));
                if emojis.is_empty() {
                    d.notice = Some(t!("drawer-no-reactions-allowed-here").to_owned());
                }
                d.tabs = emojis
                    .iter()
                    .map(|e| DrawerTab {
                        label: e.clone(),
                        active: own.contains(e),
                        action: Action::Message(MessageOp::React(e.clone()), *message_id),
                    })
                    .collect();
                d
            }
            Overlay::LinkPicker { links } => {
                let mut d = DrawerVm::titled(t!("drawer-open-a-link"));
                d.rows = links
                    .iter()
                    .map(|link| {
                        let open = cmd(BackendCommand::OpenUrl(link.clone()));
                        DrawerRow::new(link.clone(), "", open)
                    })
                    .collect();
                d
            }
            Overlay::CommandGuide => {
                let mut d = DrawerVm::titled(t!("drawer-shortcuts-guide"));
                let page = if self.auth.is_ready() {
                    SettingsPage::Root
                } else {
                    SettingsPage::SignedOut
                };
                d.back = Some(Action::Open(Open::Settings(page)));
                d.lines = shortcuts().map(str::to_owned).to_vec();
                d
            }
            Overlay::EditProfile { field, saving, .. } => {
                let mut d = DrawerVm::titled(t!("drawer-edit-profile"));
                d.back = Some(Action::Open(Open::Settings(SettingsPage::Root)));
                if *saving {
                    d.notice = Some(t!("drawer-saving").to_owned());
                }
                d.tabs = ProfileField::ALL
                    .into_iter()
                    .map(|f| DrawerTab {
                        label: f.label().to_owned(),
                        active: f == *field,
                        action: Action::EditProfileField(f),
                    })
                    .collect();
                d.input = Some(DrawerInput {
                    placeholder: field.label(),
                    hint: "",
                });
                d.rows.push(DrawerRow::option(
                    t!("drawer-save"),
                    t!("drawer-update-your-telegram-profile"),
                    Some(Action::SubmitOverlay),
                ));
                d
            }
            Overlay::FindChat { lookup, .. } => {
                let mut d = DrawerVm::titled(t!("drawer-find-username"));
                d.notice = match lookup {
                    Lookup::Typing => None,
                    Lookup::Searching => Some(t!("drawer-searching").to_owned()),
                    Lookup::Failed(why) => Some(why.clone()),
                };
                d.input = Some(DrawerInput {
                    placeholder: "@username",
                    hint: t!("drawer-press-enter-to-open-the"),
                });
                d
            }
            Overlay::SearchMessages {
                results, filter, ..
            } => {
                let mut d = DrawerVm::titled(t!("drawer-search-messages"));
                d.input = Some(DrawerInput {
                    placeholder: t!("drawer-search-this-chat"),
                    hint: t!("drawer-press-enter-to-search"),
                });
                let now = self.clock.now_unix() as i32;
                let day_start = now - (now.rem_euclid(86_400));
                let week_start = day_start - 6 * 86_400;
                d.tabs = vec![
                    DrawerTab {
                        label: t!("drawer-search-date-today").to_owned(),
                        active: filter.min_date == Some(day_start),
                        action: Action::SetSearchDateFilter {
                            min_date: Some(day_start),
                            max_date: None,
                        },
                    },
                    DrawerTab {
                        label: t!("drawer-search-date-week").to_owned(),
                        active: filter.min_date == Some(week_start),
                        action: Action::SetSearchDateFilter {
                            min_date: Some(week_start),
                            max_date: None,
                        },
                    },
                ];
                if !filter.is_empty() {
                    d.tabs.push(DrawerTab {
                        label: t!("drawer-search-date-clear").to_owned(),
                        active: false,
                        action: Action::ClearSearchFilters,
                    });
                }
                d.notice = search_notice(results);
                d.rows = found(results)
                    .iter()
                    .map(|m| {
                        DrawerRow::new(
                            m.pinned_strip_preview(60),
                            self.format_short_timestamp(m.timestamp()),
                            jump(m.id()),
                        )
                    })
                    .collect();
                d
            }
            Overlay::GlobalSearch { results, .. } => {
                let mut d = DrawerVm::titled(t!("drawer-search-all-chats"));
                d.input = Some(DrawerInput {
                    placeholder: t!("drawer-search-every-chat"),
                    hint: t!("drawer-press-enter-to-search"),
                });
                d.notice = search_notice(results);
                d.rows = found(results)
                    .iter()
                    .map(|hit| {
                        DrawerRow::new(
                            hit.message.pinned_strip_preview(60),
                            format!(
                                "{} · {}",
                                hit.chat_title,
                                self.format_short_timestamp(hit.message.timestamp())
                            ),
                            Some(Action::JumpToChatMessage {
                                chat_id: hit.chat_id,
                                message_id: hit.message.id(),
                            }),
                        )
                    })
                    .collect();
                d
            }
            Overlay::PinnedMessages { messages } => {
                let mut d = DrawerVm::titled(t!("drawer-pinned-messages"));
                if messages.is_empty() {
                    d.notice = Some(t!("drawer-no-pinned-messages").to_owned());
                }
                d.rows = messages
                    .iter()
                    .map(|m| DrawerRow {
                        sides: m
                            .media()
                            .map(|_| {
                                side(
                                    t!("drawer-open-media"),
                                    Action::Command(BackendCommand::OpenMedia(m.id())),
                                )
                            })
                            .into_iter()
                            .collect(),
                        ..DrawerRow::new(
                            m.pinned_strip_preview(70),
                            self.format_short_timestamp(m.timestamp()),
                            jump(m.id()),
                        )
                    })
                    .collect();
                d
            }
            Overlay::Topics => {
                let mut d = DrawerVm::titled(t!("drawer-topics"));
                d.rows.push(DrawerRow::new(
                    t!("drawer-all-messages"),
                    t!("drawer-view-the-entire-forum"),
                    Some(Action::SelectTopic(None)),
                ));
                d.rows
                    .extend(self.store.open_chat_topics_snapshot().into_iter().map(|t| {
                        let sub = t
                            .last_message
                            .as_ref()
                            .map(|m| m.pinned_strip_preview(40))
                            .unwrap_or_default();
                        DrawerRow::new(t.name, sub, Some(Action::SelectTopic(Some(t.topic_id))))
                    }));
                d
            }
            Overlay::Profile {
                chat_id,
                tab,
                items,
                loading,
                media,
                ..
            } => {
                let d = self.profile_vm(*chat_id, *tab, items, *loading);
                if *media {
                    // The rest is on the page it goes back to
                    DrawerVm {
                        title: tab.label().to_owned(),
                        back: Some(Action::CloseProfileMedia),
                        profile: None,
                        tabs: Vec::new(),
                        members: None,
                        ..d
                    }
                } else {
                    d
                }
            }
            Overlay::ForwardPicker {
                filter,
                send_copy,
                drop_captions,
                comment,
                include_comment,
                ..
            } => {
                let mut d = DrawerVm::titled(t!("drawer-forward-to"));
                d.subtitle = t!("drawer-select-a-destination-chat").to_owned();
                d.input = Some(DrawerInput {
                    placeholder: t!("drawer-search-chats"),
                    hint: "",
                });
                d.bulk = Some(DrawerRow::toggle(
                    t!("drawer-hide-sender-name-send-as"),
                    t!("drawer-forward-without-the-author-header"),
                    *send_copy,
                    Action::ToggleForwardCopy,
                ));
                let chats = filter_chats(self.store.chat_list(), ChatFolderFilter::All, filter);
                if chats.is_empty() {
                    d.notice = Some(t!("drawer-no-matching-chats").to_owned());
                }
                for c in chats.into_iter().take(FORWARD_CHATS) {
                    let chat_id = c.chat_id;
                    let chat_name = c.chat_name;
                    d.rows.push(DrawerRow::new(
                        chat_name.clone(),
                        "",
                        Some(Action::ForwardTo(chat_id)),
                    ));
                    if chat_id == self.open_chat_id() && self.store.is_forum(chat_id) {
                        for topic in self.store.open_chat_topics_snapshot().into_iter().take(8) {
                            d.rows.push(DrawerRow::new(
                                format!("{chat_name} › {}", topic.name),
                                t!("chat-view-forum"),
                                Some(Action::ForwardToTopic {
                                    chat_id,
                                    topic_id: topic.topic_id,
                                }),
                            ));
                        }
                    }
                }
                d.rows.push(DrawerRow::toggle(
                    t!("drawer-drop-captions"),
                    t!("drawer-drop-captions-hint"),
                    *drop_captions,
                    Action::ToggleForwardDropCaptions,
                ));
                if !comment.trim().is_empty() {
                    d.rows.push(DrawerRow::toggle(
                        t!("drawer-include-comment"),
                        t!(
                            "drawer-include-comment-hint",
                            comment = super::ellipsize(comment, 48)
                        ),
                        *include_comment,
                        Action::ToggleForwardComment,
                    ));
                }
                d
            }
            Overlay::PinConfirm {
                silent,
                only_for_self,
                ..
            } => {
                let mut d = DrawerVm::titled(t!("drawer-pin-message"));
                d.rows.push(DrawerRow::toggle(
                    t!("drawer-pin-silent"),
                    t!("drawer-pin-silent-hint"),
                    *silent,
                    Action::TogglePinSilent,
                ));
                d.rows.push(DrawerRow::toggle(
                    t!("drawer-pin-only-for-self"),
                    t!("drawer-pin-only-for-self-hint"),
                    *only_for_self,
                    Action::TogglePinOnlyForSelf,
                ));
                d.bulk = Some(DrawerRow::option(
                    t!("drawer-pin-confirm"),
                    "",
                    Some(Action::ConfirmPin),
                ));
                d
            }
            Overlay::SendAsPrompt {
                paths, has_spoiler, ..
            } => {
                let mut d = DrawerVm::titled(t!("drawer-send-media"));
                d.lines = paths
                    .iter()
                    .take(SEND_FILES_LISTED)
                    .map(|p| {
                        Path::new(p)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(p)
                            .to_owned()
                    })
                    .collect();
                let extra = paths.len().saturating_sub(d.lines.len());
                if extra > 0 {
                    d.lines.push(t!("drawer-more-files", count = extra));
                }
                d.input = Some(DrawerInput {
                    placeholder: t!("drawer-optional-caption"),
                    hint: "",
                });
                if paths.iter().any(can_send_as_photo) {
                    d.rows.push(DrawerRow::option(
                        t!("drawer-send-as-photo"),
                        t!("drawer-fast-inline-preview"),
                        Some(Action::SendFilesAs(true)),
                    ));
                }
                d.rows.push(DrawerRow::option(
                    t!("drawer-send-as-file"),
                    t!("drawer-no-compression"),
                    Some(Action::SendFilesAs(false)),
                ));
                d.rows.push(DrawerRow::toggle(
                    t!("drawer-media-spoiler"),
                    t!("drawer-media-spoiler-hint"),
                    *has_spoiler,
                    Action::ToggleSendAsSpoiler,
                ));
                if paths.len() > 1 {
                    for (index, path) in paths.iter().take(SEND_FILES_LISTED).enumerate() {
                        let name = Path::new(path)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(path)
                            .to_owned();
                        let mut sides = Vec::new();
                        if index > 0 {
                            sides.push(side(
                                t!("drawer-move-up"),
                                Action::MoveSendAsItem { index, delta: -1 },
                            ));
                        }
                        if index + 1 < paths.len() {
                            sides.push(side(
                                t!("drawer-move-down"),
                                Action::MoveSendAsItem { index, delta: 1 },
                            ));
                        }
                        d.rows.push(DrawerRow {
                            sides,
                            ..DrawerRow::new(format!("{}. {name}", index + 1), "", None)
                        });
                    }
                }
                d
            }
            Overlay::Sessions { sessions } => {
                let mut d = DrawerVm::titled(t!("drawer-active-sessions"));
                d.back = Some(Action::Open(Open::Settings(
                    SettingsPage::PrivacyAndSecurity,
                )));
                let Some(sessions) = sessions else {
                    d.notice = Some(t!("drawer-loading").to_owned());
                    return Some(d);
                };
                if sessions.len() > 1 {
                    d.bulk = Some(self.confirmed(
                        "terminate-others",
                        DrawerRow {
                            danger: true,
                            ..DrawerRow::option(
                                t!("drawer-terminate-all-other-sessions"),
                                t!("drawer-log-out-all-other-devices"),
                                cmd(BackendCommand::TerminateAllOtherSessions),
                            )
                        },
                    ));
                }
                d.rows.extend(sessions.iter().map(|s| {
                    let title = format!("{} · {}", s.application, s.device);
                    if s.is_current {
                        return DrawerRow::new(
                            title,
                            t!("drawer-current", location = s.location),
                            None,
                        );
                    }
                    let name = s.application.clone();
                    let row = DrawerRow::new(
                        title,
                        if s.is_unconfirmed {
                            t!(
                                "drawer-new-unconfirmed",
                                location = s.location,
                                last_active = s.last_active
                            )
                        } else {
                            format!("{} · {}", s.location, s.last_active)
                        },
                        cmd(BackendCommand::TerminateSession {
                            id: s.id,
                            name: name.clone(),
                        }),
                    );
                    DrawerRow {
                        sides: s
                            .is_unconfirmed
                            .then(|| {
                                side(
                                    t!("drawer-its-me"),
                                    Action::Command(BackendCommand::ConfirmSession {
                                        id: s.id,
                                        name,
                                    }),
                                )
                            })
                            .into_iter()
                            .collect(),
                        ..self.confirmed(&format!("terminate-{}", s.id), row)
                    }
                }));
                d
            }
            Overlay::Storage { usage } => {
                let mut d = DrawerVm::titled(t!("drawer-storage-cache"));
                d.back = Some(Action::Open(Open::Settings(SettingsPage::Advanced)));
                match usage {
                    None => d.notice = Some(t!("drawer-loading").to_owned()),
                    Some(u) => {
                        d.bulk = Some(self.confirmed(
                            "clear-cache",
                            DrawerRow::new(
                                t!("drawer-clear-all-cache", size = format_size(u.files_size)),
                                t!("drawer-cached-files", count = u.file_count),
                                cmd(BackendCommand::ClearCache(None)),
                            ),
                        ));
                        d.rows.extend(u.chats.iter().map(|c| {
                            self.confirmed(
                                &format!("clear-cache-{}", c.chat_id),
                                DrawerRow::new(
                                    c.title.clone(),
                                    t!("drawer-files", size = format_size(c.size), count = c.count),
                                    cmd(BackendCommand::ClearCache(Some(c.chat_id))),
                                ),
                            )
                        }));
                    }
                }
                d
            }
            Overlay::Downloads => {
                let mut d = DrawerVm::titled(t!("drawer-downloads"));
                let transfers = self.store.transfers();
                if transfers.is_empty() {
                    d.notice = Some(t!("drawer-no-downloads-yet").to_owned());
                }
                if transfers.iter().any(|t| t.is_finished()) {
                    d.bulk = Some(DrawerRow::option(
                        t!("drawer-clear-finished"),
                        "",
                        cmd(BackendCommand::ClearFinishedTransfers),
                    ));
                }
                d.rows = transfers
                    .into_iter()
                    .map(|t| DrawerRow {
                        icon: Some(transfer_icon(&t.state)),
                        sides: (!t.is_finished())
                            .then(|| {
                                side(
                                    t!("drawer-cancel"),
                                    Action::Command(BackendCommand::CancelTransfer(t.file_id)),
                                )
                            })
                            .into_iter()
                            .collect(),
                        ..DrawerRow::new(
                            t.name.clone(),
                            t.status_text(),
                            cmd(match t.state {
                                TransferState::Downloading => {
                                    BackendCommand::PauseTransfer(t.file_id)
                                }
                                TransferState::Done => {
                                    BackendCommand::ResumeTransfer(t.file_id, TransferPurpose::Open)
                                }
                                _ => BackendCommand::ResumeTransfer(t.file_id, t.purpose),
                            }),
                        )
                    })
                    .collect();
                d
            }
            Overlay::BlockedList { blocked } => {
                let mut d = DrawerVm::titled(t!("drawer-blocked-users"));
                d.back = Some(Action::Open(Open::Settings(
                    SettingsPage::PrivacyAndSecurity,
                )));
                let Some(blocked) = blocked else {
                    d.notice = Some(t!("drawer-loading").to_owned());
                    return Some(d);
                };
                if blocked.is_empty() {
                    d.notice = Some(t!("drawer-nobody-is-blocked").to_owned());
                }
                d.rows = blocked
                    .iter()
                    .map(|b| {
                        DrawerRow::new(
                            b.name.clone(),
                            t!("drawer-unblock"),
                            cmd(BackendCommand::UnblockSender(b.sender)),
                        )
                    })
                    .collect();
                d
            }
            Overlay::PrivacySettings { settings } => {
                let mut d = DrawerVm::titled(t!("drawer-privacy-security"));
                d.back = Some(Action::Open(Open::Settings(
                    SettingsPage::PrivacyAndSecurity,
                )));
                match settings {
                    None => d.notice = Some(t!("drawer-loading").to_owned()),
                    Some(ps) => {
                        d.rows.push(DrawerRow::toggle(
                            t!("drawer-show-read-date"),
                            on_off(ps.show_read_date),
                            ps.show_read_date,
                            Action::Command(BackendCommand::SetShowReadDate(!ps.show_read_date)),
                        ));
                        let person = self.open_chat_person();
                        d.rows.extend(ps.rules.iter().map(|(setting, rules)| {
                            let mut next = rules.clone();
                            next.audience = rules.audience.next(setting.audiences());
                            let person = person.as_ref().filter(|_| setting.has_exceptions());
                            DrawerRow {
                                sides: person
                                    .map(|(id, name)| exceptions(*setting, rules, *id, name))
                                    .unwrap_or_default(),
                                ..DrawerRow::option(
                                    setting.label(),
                                    rules.summary(),
                                    cmd(BackendCommand::SetPrivacyRules(*setting, next)),
                                )
                                .valued(rules.summary())
                            }
                        }));
                    }
                }
                d
            }
            Overlay::NotificationSettings { settings } => {
                let mut d = DrawerVm::titled(t!("drawer-notifications"));
                d.back = Some(Action::Open(Open::Settings(SettingsPage::Root)));
                match settings {
                    None => d.notice = Some(t!("drawer-loading").to_owned()),
                    Some(ns) => {
                        if let Some(chat) = &ns.chat {
                            d.subtitle = chat.title.clone();
                            d.rows.extend(chat.scope.options().iter().map(|&option| {
                                notification_row(
                                    &chat.title,
                                    NotificationTarget::Chat(chat.chat_id),
                                    option,
                                    ns.effective(chat, option),
                                    Some(chat.chat_id),
                                )
                            }));
                        }
                        for scope in &ns.scopes {
                            d.rows.extend(scope.scope.options().iter().map(|&option| {
                                notification_row(
                                    scope.scope.label(),
                                    NotificationTarget::Scope(scope.scope),
                                    option,
                                    scope.get(option),
                                    ns.chat.as_ref().map(|c| c.chat_id),
                                )
                            }));
                        }
                    }
                }
                d
            }
            Overlay::SponsoredInfo { chat_id, message } => {
                let mut d = DrawerVm::titled(t!("drawer-sponsored-title"));
                d.subtitle = message.title.clone();
                d.lines.push(t!("drawer-sponsored-explain").to_owned());
                for line in message.disclosure_lines() {
                    d.lines.push(line.to_owned());
                }
                if message.has_url() || !message.button_text.trim().is_empty() {
                    let label = if message.button_text.trim().is_empty() {
                        t!("chat-view-sponsored-open").to_owned()
                    } else {
                        message.button_text.clone()
                    };
                    d.rows.push(DrawerRow::new(
                        label,
                        message.sponsor_url.clone(),
                        Some(Action::ClickSponsoredMessage {
                            chat_id: *chat_id,
                            message_id: message.message_id,
                        }),
                    ));
                }
                d
            }
            #[cfg(feature = "timed-ttl")]
            Overlay::TimedMutePicker { chat_id } => {
                let mut d = DrawerVm::titled(t!("drawer-mute-duration"));
                for preset in tgrs_core::model::MuteDuration::ALL {
                    d.rows.push(DrawerRow::option(
                        preset.label(),
                        "",
                        cmd(BackendCommand::MuteChatFor {
                            chat_id: *chat_id,
                            duration_secs: preset.seconds(),
                        }),
                    ));
                }
                d
            }
            #[cfg(feature = "timed-ttl")]
            Overlay::ChatAutoDeletePicker { chat_id } => {
                let mut d = DrawerVm::titled(t!("drawer-chat-auto-delete"));
                for preset in tgrs_core::model::AutoDeleteTtl::ALL {
                    d.rows.push(DrawerRow::option(
                        preset.label(),
                        "",
                        cmd(BackendCommand::SetChatAutoDelete {
                            chat_id: *chat_id,
                            ttl_secs: preset.seconds(),
                        }),
                    ));
                }
                d
            }
            #[cfg(feature = "timed-ttl")]
            Overlay::TtlSettings {
                default_auto_delete_secs,
                account_ttl_days,
            } => {
                let mut d = DrawerVm::titled(t!("drawer-ttl-settings"));
                d.back = Some(Action::Open(Open::Settings(
                    SettingsPage::PrivacyAndSecurity,
                )));
                match (default_auto_delete_secs, account_ttl_days) {
                    (None, _) | (_, None) => d.notice = Some(t!("drawer-loading").to_owned()),
                    (Some(cur_del), Some(cur_days)) => {
                        for preset in tgrs_core::model::AutoDeleteTtl::ALL {
                            d.rows.push(DrawerRow::choice(
                                t!("drawer-global-auto-delete", label = preset.label()),
                                "",
                                *cur_del == preset.seconds(),
                                Action::Command(BackendCommand::SetDefaultAutoDelete(
                                    preset.seconds(),
                                )),
                            ));
                        }
                        for preset in tgrs_core::model::AccountTtlDays::ALL {
                            d.rows.push(DrawerRow::choice(
                                t!("drawer-account-ttl", label = preset.label()),
                                "",
                                *cur_days == preset.days(),
                                Action::Command(BackendCommand::SetAccountTtlDays(preset.days())),
                            ));
                        }
                    }
                }
                d
            }
            #[cfg(feature = "timed-ttl")]
            Overlay::ReadBy { participants, .. } => {
                let mut d = DrawerVm::titled(t!("drawer-seen-by"));
                match participants {
                    None => d.notice = Some(t!("drawer-loading").to_owned()),
                    Some(list) if list.is_empty() => {
                        d.notice = Some(t!("drawer-seen-by-none").to_owned());
                    }
                    Some(list) => {
                        for p in list {
                            let name = self
                                .store
                                .sender_name(tgrs_core::model::TdMessageSender::User(p.user_id))
                                .unwrap_or_else(|| format!("User #{}", p.user_id));
                            d.rows.push(DrawerRow::new(
                                name,
                                self.format_short_timestamp(p.read_date),
                                None,
                            ));
                        }
                    }
                }
                d
            }
            #[cfg(feature = "contacts")]
            Overlay::Contacts { filter, contacts } => {
                let mut d = DrawerVm::titled(t!("drawer-contacts"));
                d.input = Some(DrawerInput {
                    placeholder: t!("drawer-search-contacts"),
                    hint: "",
                });
                d.bulk = Some(DrawerRow::with_icon(
                    Icon::AddContact,
                    t!("drawer-add-contact"),
                    t!("drawer-add-contact-hint"),
                    Some(Action::Open(Open::AddContact)),
                ));
                let open_chat_id = self.open_chat_id();
                match contacts {
                    None => d.notice = Some(t!("drawer-loading").to_owned()),
                    Some(list) => {
                        let matched: Vec<_> =
                            list.iter().filter(|c| c.matches_query(filter)).collect();
                        if matched.is_empty() {
                            d.notice = Some(t!("drawer-no-contacts").to_owned());
                        }
                        d.rows = matched
                            .into_iter()
                            .map(|c| {
                                let name = c.full_name();
                                let mut parts = Vec::new();
                                if !c.username.is_empty() {
                                    parts.push(format!("@{}", c.username));
                                }
                                if !c.phone_number.is_empty() {
                                    parts.push(c.phone_number.clone());
                                }
                                if c.is_online {
                                    parts.push("online".to_owned());
                                }
                                let mut sides = Vec::new();
                                if open_chat_id != 0 {
                                    sides.push(side(
                                        t!("drawer-share-contact"),
                                        Action::Command(BackendCommand::ShareContact {
                                            chat_id: open_chat_id,
                                            contact: tgrs_core::model::MessageContact {
                                                phone_number: c.phone_number.clone(),
                                                first_name: c.first_name.clone(),
                                                last_name: c.last_name.clone(),
                                                user_id: c.user_id,
                                            },
                                        }),
                                    ));
                                }
                                sides.push(side(
                                    t!("drawer-remove-contact"),
                                    Action::Confirm {
                                        key: format!("delete-contact-{}", c.user_id),
                                        action: Box::new(Action::Command(
                                            BackendCommand::DeleteContact(c.user_id),
                                        )),
                                    },
                                ));
                                DrawerRow {
                                    sides,
                                    ..DrawerRow::new(
                                        name,
                                        parts.join(" · "),
                                        Some(Action::OpenChat(c.user_id)),
                                    )
                                }
                            })
                            .collect();
                    }
                }
                d
            }
            #[cfg(feature = "contacts")]
            Overlay::AddContact { .. } => {
                let mut d = DrawerVm::titled(t!("drawer-add-contact"));
                d.back = Some(Action::Open(Open::Contacts));
                d.input = Some(DrawerInput {
                    placeholder: t!("drawer-add-contact-hint"),
                    hint: "",
                });
                d.rows.push(DrawerRow::option(
                    t!("drawer-save"),
                    t!("drawer-add-contact-hint"),
                    Some(Action::SubmitOverlay),
                ));
                d
            }
            #[cfg(feature = "scheduled-messages")]
            Overlay::SchedulePrompt { text, .. } => {
                let mut d = DrawerVm::titled(t!("drawer-schedule-message"));
                d.subtitle = text.clone();
                d.input = Some(DrawerInput {
                    placeholder: t!("drawer-schedule-placeholder"),
                    hint: t!("drawer-schedule-hint"),
                });
                d.rows.push(DrawerRow::option(
                    t!("drawer-schedule-message"),
                    t!("drawer-schedule-hint"),
                    Some(Action::SubmitOverlay),
                ));
                d
            }
            #[cfg(feature = "scheduled-messages")]
            Overlay::ScheduledMessages { chat_id, messages } => {
                let mut d = DrawerVm::titled(t!("drawer-scheduled-messages"));
                match messages {
                    None => d.notice = Some(t!("drawer-loading").to_owned()),
                    Some(list) if list.is_empty() => {
                        d.notice = Some(t!("drawer-no-scheduled").to_owned());
                    }
                    Some(list) => {
                        d.rows = list
                            .iter()
                            .map(|item| {
                                let when =
                                    if item.schedule_date == tgrs_core::model::SEND_WHEN_ONLINE {
                                        t!("drawer-when-online").to_owned()
                                    } else {
                                        self.format_short_timestamp(item.schedule_date)
                                    };
                                let msg_id = item.message.id();
                                DrawerRow {
                                    sides: vec![
                                        side(
                                            t!("drawer-send-now"),
                                            Action::Command(BackendCommand::SendScheduledNow {
                                                chat_id: *chat_id,
                                                message_ids: vec![msg_id],
                                            }),
                                        ),
                                        side(
                                            t!("drawer-delete-scheduled"),
                                            Action::Command(
                                                BackendCommand::DeleteScheduledMessages {
                                                    chat_id: *chat_id,
                                                    message_ids: vec![msg_id],
                                                },
                                            ),
                                        ),
                                    ],
                                    ..DrawerRow::new(
                                        item.message.pinned_strip_preview(64),
                                        when,
                                        None,
                                    )
                                }
                            })
                            .collect();
                    }
                }
                d
            }
            #[cfg(feature = "scheduled-messages")]
            Overlay::Stash => {
                let mut d = DrawerVm::titled(t!("drawer-stash"));
                if self.stashed.is_empty() {
                    d.notice = Some(t!("drawer-stash-empty").to_owned());
                } else {
                    d.rows = self
                        .stashed
                        .iter()
                        .enumerate()
                        .map(|(idx, s)| DrawerRow {
                            sides: vec![side(
                                t!("drawer-stash-delete"),
                                Action::DeleteStashed(idx),
                            )],
                            ..DrawerRow::new(
                                s.text.clone(),
                                self.format_short_timestamp(s.created_at),
                                Some(Action::RestoreStashed(idx)),
                            )
                        })
                        .collect();
                }
                d
            }
            #[cfg(feature = "extended-profile")]
            Overlay::WebSessions { sessions } => {
                let mut d = DrawerVm::titled(t!("drawer-web-sessions"));
                d.back = Some(Action::Open(Open::Settings(
                    SettingsPage::PrivacyAndSecurity,
                )));
                match sessions {
                    None => d.notice = Some(t!("drawer-loading").to_owned()),
                    Some(list) if list.is_empty() => {
                        d.notice = Some(t!("drawer-no-web-sessions").to_owned());
                    }
                    Some(list) => {
                        d.bulk = Some(self.confirmed(
                            "disconnect-all-web",
                            DrawerRow::with_icon(
                                self.icon_or(Icon::Block, Icon::Close),
                                t!("drawer-disconnect-all-websites"),
                                "",
                                cmd(BackendCommand::DisconnectAllWebSessions),
                            ),
                        ));
                        d.rows = list
                            .iter()
                            .map(|w| {
                                let sub = format!(
                                    "{} · {} · {}",
                                    w.browser,
                                    w.platform,
                                    self.format_short_timestamp(w.date_active)
                                );
                                DrawerRow {
                                    sides: vec![side(
                                        t!("drawer-disconnect-website"),
                                        Action::Command(BackendCommand::DisconnectWebSession(
                                            w.hash,
                                        )),
                                    )],
                                    ..DrawerRow::new(w.domain.clone(), sub, None)
                                }
                            })
                            .collect();
                    }
                }
                d
            }
            #[cfg(feature = "extended-profile")]
            Overlay::ProfileQr { link } => {
                let mut d = DrawerVm::titled(t!("drawer-profile-qr"));
                d.subtitle = link.clone();
                d.qr = self.qr().cloned();
                d.rows.push(DrawerRow::with_icon(
                    self.icon_or(Icon::Copy, Icon::Link),
                    t!("drawer-profile-qr-copy"),
                    link.clone(),
                    cmd(BackendCommand::CopyText(link.clone())),
                ));
                d
            }
            #[cfg(feature = "extended-profile")]
            Overlay::ExtendedProfileEditor { .. } => {
                let mut d = DrawerVm::titled(t!("drawer-extended-profile"));
                d.back = Some(Action::Open(Open::Settings(SettingsPage::Root)));
                d.input = Some(DrawerInput {
                    placeholder: t!("drawer-birthday-placeholder"),
                    hint: "",
                });
                d.rows.push(DrawerRow::option(
                    t!("drawer-save-birthday"),
                    t!("drawer-birthday-placeholder"),
                    Some(Action::SubmitOverlay),
                ));
                d.rows.push(DrawerRow::option(
                    t!("drawer-unlink-channel"),
                    "",
                    cmd(BackendCommand::UpdatePersonalChannel(None)),
                ));
                for chat in self.store.chat_list() {
                    if chat.kind == tgrs_core::model::ChatKind::Channel {
                        d.rows.push(DrawerRow::option(
                            t!("drawer-link-channel", title = chat.chat_name),
                            "",
                            cmd(BackendCommand::UpdatePersonalChannel(Some(chat.chat_id))),
                        ));
                    }
                }
                for color in tgrs_core::model::ProfileColorOption::ALL {
                    d.rows.push(DrawerRow::option(
                        t!("drawer-accent-color", label = color.label),
                        "",
                        cmd(BackendCommand::UpdateProfileColor(Some(color.id))),
                    ));
                }
                d
            }
            #[cfg(feature = "tdesktop-theme")]
            Overlay::CloudThemes { themes } => {
                let mut d = DrawerVm::titled(t!("drawer-cloud-themes"));
                d.back = Some(Action::Open(Open::Settings(SettingsPage::Root)));
                d.bulk = Some(DrawerRow::with_icon(
                    Icon::Palette,
                    t!("drawer-create-cloud-theme"),
                    t!("drawer-create-cloud-theme-hint"),
                    Some(Action::Open(Open::CloudThemeEditor(None))),
                ));
                d.rows.push(DrawerRow::with_icon(
                    Icon::Download,
                    t!("drawer-import-tdesktop-theme"),
                    t!("drawer-import-tdesktop-theme-hint"),
                    Some(Action::Open(Open::ImportTdesktopTheme)),
                ));
                d.rows.push(DrawerRow::with_icon(
                    Icon::FolderArchive,
                    t!("drawer-export-tdesktop-theme"),
                    "",
                    cmd(BackendCommand::ExportTdesktopTheme),
                ));
                match themes {
                    None => d.notice = Some(t!("drawer-loading").to_owned()),
                    Some(list) if list.is_empty() => {
                        d.notice = Some(t!("drawer-no-cloud-themes").to_owned());
                    }
                    Some(list) => {
                        for th in list {
                            let hex = tgrs_core::model::format_rgb_hex(th.accent_color);
                            let mode = if th.is_dark { "dark" } else { "light" };
                            let seed = format!("{} {hex} {mode}", th.title);
                            let sub = format!("@{slug} · {hex} · {mode}", slug = th.slug);
                            d.rows.push(DrawerRow {
                                sides: vec![
                                    side(
                                        t!("drawer-edit-cloud-theme"),
                                        Action::Open(Open::CloudThemeEditor(Some((
                                            th.id,
                                            th.access_hash,
                                            seed,
                                        )))),
                                    ),
                                    side(
                                        t!("drawer-save-cloud-theme"),
                                        Action::Command(BackendCommand::SaveCloudTheme {
                                            id: th.id,
                                            access_hash: th.access_hash,
                                            unsave: false,
                                        }),
                                    ),
                                    side(
                                        t!("drawer-unsave-cloud-theme"),
                                        Action::Command(BackendCommand::SaveCloudTheme {
                                            id: th.id,
                                            access_hash: th.access_hash,
                                            unsave: true,
                                        }),
                                    ),
                                ],
                                ..DrawerRow::new(
                                    th.title.clone(),
                                    sub,
                                    cmd(BackendCommand::InstallCloudTheme {
                                        id: th.id,
                                        access_hash: th.access_hash,
                                        is_dark: th.is_dark,
                                    }),
                                )
                            });
                        }
                    }
                }
                d
            }
            #[cfg(feature = "tdesktop-theme")]
            Overlay::CloudThemeEditor { .. } => {
                let mut d = DrawerVm::titled(t!("drawer-cloud-theme-editor"));
                d.back = Some(Action::Open(Open::CloudThemes));
                d.input = Some(DrawerInput {
                    placeholder: t!("drawer-create-cloud-theme-hint"),
                    hint: "",
                });
                d.rows.push(DrawerRow::option(
                    t!("drawer-save"),
                    t!("drawer-create-cloud-theme-hint"),
                    Some(Action::SubmitOverlay),
                ));
                d
            }
            #[cfg(feature = "tdesktop-theme")]
            Overlay::ImportTdesktopTheme { .. } => {
                let mut d = DrawerVm::titled(t!("drawer-import-tdesktop-theme"));
                d.back = Some(Action::Open(Open::CloudThemes));
                d.input = Some(DrawerInput {
                    placeholder: t!("drawer-import-tdesktop-theme-hint"),
                    hint: "",
                });
                d.rows.push(DrawerRow::option(
                    t!("drawer-import-tdesktop-theme"),
                    t!("drawer-import-tdesktop-theme-hint"),
                    Some(Action::SubmitOverlay),
                ));
                d
            }
        })
    }

    fn main_menu_page(&self) -> DrawerVm {
        let mut d = DrawerVm::titled(t!("drawer-menu"));
        d.subtitle = self.store.my_name().unwrap_or_default();
        let open = |o: Open| Some(Action::Open(o));
        d.rows = vec![
            DrawerRow::with_icon(
                Icon::Profile,
                t!("drawer-my-profile"),
                t!("drawer-how-others-see-you"),
                open(Open::Profile(self.store.me())),
            ),
            DrawerRow::with_icon(
                Icon::Saved,
                t!("drawer-saved-messages"),
                t!("drawer-your-cloud-notes"),
                Some(Action::OpenSavedMessages),
            ),
            #[cfg(feature = "contacts")]
            DrawerRow::with_icon(
                Icon::Contacts,
                t!("drawer-contacts"),
                t!("drawer-contacts-hint"),
                open(Open::Contacts),
            ),
            #[cfg(feature = "scheduled-messages")]
            DrawerRow::with_icon(
                Icon::Stash,
                t!("drawer-stash"),
                t!("drawer-stash-hint"),
                open(Open::Stash),
            ),
            DrawerRow::with_icon(
                Icon::Search,
                t!("drawer-search-all-chats"),
                t!("drawer-search-messages-across-every-chat"),
                open(Open::GlobalSearch),
            ),
            DrawerRow::with_icon(
                Icon::Username,
                t!("drawer-find-username"),
                t!("drawer-open-a-public-chat-or"),
                open(Open::FindChat),
            ),
            DrawerRow::with_icon(
                Icon::Download,
                t!("drawer-downloads"),
                t!("drawer-active-and-recent-file-transfers"),
                open(Open::Downloads),
            ),
            DrawerRow::with_icon(
                Icon::Settings,
                t!("drawer-settings"),
                t!("drawer-settings-hint"),
                open(Open::Settings(SettingsPage::Root)),
            ),
        ];
        d
    }

    fn settings_vm(&self, page: SettingsPage) -> DrawerVm {
        let open = |o: Open| Some(Action::Open(o));
        match page {
            SettingsPage::Root => {
                let mut d = DrawerVm::titled(t!("drawer-settings"));
                d.subtitle = self.store.my_name().unwrap_or_default();
                // From the edge of the window it is gone by then
                let menu = self.config.menus.main == Main::Page;
                d.back = menu.then_some(Action::Open(Open::MainMenu));
                d.me = Some(self.settings_cover());
                d.rows = vec![
                    DrawerRow {
                        divided: true,
                        ..DrawerRow::with_icon(
                            Icon::Edit,
                            t!("drawer-edit-profile"),
                            t!("drawer-change-first-name-last-name"),
                            open(Open::EditProfile),
                        )
                    },
                    #[cfg(feature = "extended-profile")]
                    DrawerRow::with_icon(
                        Icon::Birthday,
                        t!("drawer-extended-profile"),
                        t!("drawer-extended-profile-hint"),
                        open(Open::ExtendedProfileEditor),
                    ),
                    DrawerRow::with_icon(
                        Icon::Bell,
                        t!("drawer-notifications"),
                        t!("drawer-configure-desktop-alerts"),
                        open(Open::NotificationSettings(None)),
                    ),
                    DrawerRow::with_icon(
                        Icon::Lock,
                        t!("drawer-privacy-security"),
                        t!("drawer-privacy-section-hint"),
                        open(Open::Settings(SettingsPage::PrivacyAndSecurity)),
                    ),
                    DrawerRow::with_icon(
                        Icon::Advanced,
                        t!("drawer-advanced"),
                        t!("drawer-advanced-hint"),
                        open(Open::Settings(SettingsPage::Advanced)),
                    ),
                    #[cfg(feature = "tdesktop-theme")]
                    DrawerRow::with_icon(
                        Icon::Palette,
                        t!("drawer-cloud-themes"),
                        t!("drawer-cloud-themes-hint"),
                        open(Open::CloudThemes),
                    ),
                    DrawerRow {
                        divided: true,
                        ..DrawerRow::toggle(
                            t!("drawer-send-ctrl-enter"),
                            t!("drawer-send-ctrl-enter-hint"),
                            self.send_with_ctrl_enter(),
                            Action::ToggleSendWithCtrlEnter,
                        )
                    },
                    DrawerRow {
                        divided: true,
                        ..DrawerRow::with_icon(
                            Icon::Keyboard,
                            t!("drawer-shortcuts-guide"),
                            t!("drawer-keyboard-and-mouse-reference"),
                            open(Open::CommandGuide),
                        )
                    },
                    DrawerRow {
                        divided: true,
                        danger: true,
                        ..self.confirmed(
                            "log-out",
                            DrawerRow::with_icon(
                                Icon::Leave,
                                t!("drawer-log-out"),
                                t!("drawer-log-out-hint"),
                                Some(Action::Command(BackendCommand::LogOut)),
                            ),
                        )
                    },
                ];
                d
            }
            SettingsPage::SignedOut => {
                let command = |command| Some(Action::Command(command));
                let (connection, short) = if self.config.proxied {
                    (t!("drawer-connection-proxied"), t!("drawer-by-proxy"))
                } else {
                    (t!("drawer-connection-direct"), t!("drawer-by-itself"))
                };
                let mut d = DrawerVm::titled(t!("drawer-settings"));
                d.rows = vec![
                    DrawerRow {
                        divided: true,
                        value: short.to_owned(),
                        ..DrawerRow::with_icon(
                            Icon::Globe,
                            t!("drawer-connection"),
                            connection,
                            command(BackendCommand::OpenOwnFile(OwnFile::Config)),
                        )
                    },
                    DrawerRow::with_icon(
                        Icon::Palette,
                        t!("drawer-theme"),
                        t!("drawer-theme-hint"),
                        command(BackendCommand::OpenOwnFile(OwnFile::Theme)),
                    )
                    .valued("theme.toml"),
                    DrawerRow {
                        divided: true,
                        ..DrawerRow::with_icon(
                            Icon::Keyboard,
                            t!("drawer-shortcuts-guide"),
                            t!("drawer-keyboard-and-mouse-reference"),
                            open(Open::CommandGuide),
                        )
                    },
                    DrawerRow::with_icon(
                        Icon::Question,
                        t!("drawer-faq"),
                        FAQ,
                        command(BackendCommand::OpenUrl(FAQ.to_owned())),
                    ),
                ];
                d
            }
            SettingsPage::PrivacyAndSecurity => {
                let mut d = DrawerVm::titled(t!("drawer-privacy-security"));
                d.back = Some(Action::Open(Open::Settings(SettingsPage::Root)));
                d.rows = vec![
                    DrawerRow::with_icon(
                        Icon::Lock,
                        t!("drawer-privacy-security"),
                        t!("drawer-read-dates-and-privacy-rules"),
                        open(Open::Privacy),
                    ),
                    DrawerRow::with_icon(
                        self.icon_or(Icon::Block, Icon::Close),
                        t!("drawer-blocked-users"),
                        t!("drawer-manage-blocked-senders"),
                        open(Open::BlockedList),
                    ),
                    DrawerRow::with_icon(
                        Icon::Devices,
                        t!("drawer-active-sessions"),
                        t!("drawer-view-and-terminate-devices"),
                        open(Open::Sessions),
                    ),
                    #[cfg(feature = "timed-ttl")]
                    DrawerRow::with_icon(
                        Icon::Timer,
                        t!("drawer-ttl-settings"),
                        t!("drawer-ttl-settings-hint"),
                        open(Open::TtlSettings),
                    ),
                    #[cfg(feature = "extended-profile")]
                    DrawerRow::with_icon(
                        Icon::Globe,
                        t!("drawer-web-sessions"),
                        t!("drawer-web-sessions-hint"),
                        open(Open::WebSessions),
                    ),
                    #[cfg(feature = "extended-profile")]
                    DrawerRow::toggle(
                        t!("drawer-hide-phone"),
                        t!("drawer-hide-phone-hint"),
                        self.hide_phone_number,
                        Action::ToggleHidePhoneNumber,
                    ),
                ];
                d
            }
            SettingsPage::Advanced => {
                let mut d = DrawerVm::titled(t!("drawer-advanced"));
                d.back = Some(Action::Open(Open::Settings(SettingsPage::Root)));
                d.rows = vec![
                    DrawerRow::with_icon(
                        Icon::Storage,
                        t!("drawer-storage-cache"),
                        t!("drawer-inspect-and-clear-the-tdlib"),
                        open(Open::Storage),
                    ),
                    DrawerRow::with_icon(
                        Icon::Download,
                        t!("drawer-downloads"),
                        t!("drawer-active-and-recent-file-transfers"),
                        open(Open::Downloads),
                    ),
                ];
                d
            }
        }
    }

    /// The user on top of Settings.
    fn settings_cover(&self) -> MeVm {
        let profile = self.me_vm();
        let field = |name: &str| {
            let mut fields = profile.fields.iter();
            let field = fields.find(|(label, _)| *label == name);
            field.map(|(_, value)| value.clone()).unwrap_or_default()
        };
        MeVm {
            phone: field(t!("profile-phone")),
            username: field(t!("profile-username")),
            #[cfg(feature = "extended-profile")]
            qr: Some(Action::Open(Open::ProfileQr(profile.chat_id))),
            #[cfg(not(feature = "extended-profile"))]
            qr: None,
            profile,
        }
    }

    /// The user as at the top of their profile.
    pub fn me_vm(&self) -> ProfileHeaderVm {
        let me = self.store.me();
        let vm = self.profile_vm(me, SharedMediaFilter::Photos, &[], false);
        let mut header = vm.profile.unwrap_or_default();
        // The profile may not be loaded yet
        if let Some(name) = self.store.my_name().filter(|name| !name.is_empty()) {
            header.initials = initials(&name, self.config.initials);
            header.name = name;
        }
        header
    }

    pub(super) fn profile_vm(
        &self,
        chat_id: i64,
        tab: SharedMediaFilter,
        items: &[MessageEntry],
        loading: bool,
    ) -> DrawerVm {
        let mut d = DrawerVm::titled(t!("drawer-chat-info"));
        let tz = self.clock.time_zone();
        let prof = self.store.profile(chat_id, self.today(), &tz);
        let name = prof
            .as_ref()
            .map(|p| p.name.clone())
            .filter(|n| !n.is_empty())
            .unwrap_or_else(|| t!("drawer-chat", id = chat_id));
        let st = self.store.chat_state(chat_id);
        let flag = |f: fn(&tgrs_core::model::ChatState) -> bool| st.as_ref().is_some_and(f);
        let button = |on: bool, yes: &str, no: &str, op: ChatOp| DrawerTab {
            label: if on { yes } else { no }.to_owned(),
            active: false,
            action: Action::Chat(op, chat_id),
        };
        let plain = |label: &str, action: Action| DrawerTab {
            label: label.to_owned(),
            active: false,
            action,
        };
        let mut buttons = Vec::new();
        if chat_id == self.store.me() {
            buttons.push(plain(
                t!("drawer-edit-profile"),
                Action::Open(Open::EditProfile),
            ));
        } else if chat_id != self.open_chat_id() {
            buttons.push(plain(t!("drawer-open-chat"), Action::OpenChat(chat_id)));
        }
        buttons.extend([
            button(
                flag(|s| s.is_muted),
                t!("drawer-unmute"),
                t!("drawer-mute"),
                ChatOp::Run(ChatCommand::ToggleMute),
            ),
            button(
                flag(|s| s.is_pinned),
                t!("drawer-unpin"),
                t!("drawer-pin"),
                ChatOp::Run(ChatCommand::TogglePin),
            ),
            button(
                flag(|s| s.is_archived),
                t!("drawer-unarchive"),
                t!("drawer-archive"),
                ChatOp::Run(ChatCommand::ToggleArchive),
            ),
            plain(
                t!("drawer-notifications"),
                Action::Open(Open::NotificationSettings(Some(chat_id))),
            ),
            #[cfg(feature = "extended-profile")]
            plain(
                t!("drawer-profile-qr"),
                Action::Open(Open::ProfileQr(chat_id)),
            ),
        ]);
        let mut fields = prof.as_ref().map(|p| p.fields()).unwrap_or_default();
        if self.config.hide_ids {
            fields.retain(|(label, _)| *label != t!("profile-id"));
        }
        #[cfg(feature = "extended-profile")]
        if self.hide_phone_number {
            let phone_label = t!("profile-phone");
            for (label, value) in &mut fields {
                if *label == phone_label {
                    *value = "••• ••• ••••".to_owned();
                }
            }
        }
        d.profile = Some(ProfileHeaderVm {
            chat_id,
            initials: initials(&name, self.config.initials),
            avatar: self
                .store
                .chats()
                .get(&chat_id)
                .and_then(|c| c.photo.as_ref())
                .and_then(|p| self.media.path(p.id).cloned()),
            name,
            status: prof.as_ref().map(|p| p.status_line()).unwrap_or_default(),
            fields,
            buttons,
        });
        d.tabs = SharedMediaFilter::ALL
            .into_iter()
            .map(|t| DrawerTab {
                label: t.label().to_owned(),
                active: t == tab,
                action: Action::SetProfileTab(t),
            })
            .collect();
        let grid = matches!(
            tab,
            SharedMediaFilter::Photos | SharedMediaFilter::Videos | SharedMediaFilter::Gifs
        );
        if items.is_empty() {
            d.notice = Some(if loading {
                t!("drawer-loading").to_owned()
            } else {
                t!("drawer-no-shared-yet", tab = tab.label().to_lowercase())
            });
        } else if grid {
            d.grid = items
                .iter()
                .map(|m| {
                    let media = m.media();
                    let image = media.and_then(|md| {
                        (md.kind == MediaKind::Animation)
                            .then(|| self.media.path(md.file.id).cloned())
                            .flatten()
                            .or_else(|| {
                                md.inline_preview()
                                    .and_then(|p| self.media.path(p.id).cloned())
                            })
                    });
                    DrawerTile {
                        image,
                        label: media
                            .map(|md| md.kind.label())
                            .unwrap_or(t!("drawer-media"))
                            .to_owned(),
                        action: media
                            .filter(|md| md.kind != MediaKind::Animation)
                            .map(|md| Action::Command(BackendCommand::OpenMediaItem(md.clone()))),
                    }
                })
                .collect();
        } else {
            d.rows = items
                .iter()
                .map(|m| {
                    let ts = self.format_short_timestamp(m.timestamp());
                    if tab == SharedMediaFilter::Links {
                        let url = m
                            .link_preview()
                            .map(|lp| lp.url.clone())
                            .or_else(|| m.links().into_iter().next())
                            .unwrap_or_default();
                        let title = m
                            .link_preview()
                            .map(|lp| {
                                [&lp.title, &lp.site_name, &lp.url]
                                    .into_iter()
                                    .find(|s| !s.is_empty())
                                    .cloned()
                                    .unwrap_or_default()
                            })
                            .unwrap_or_else(|| m.pinned_strip_preview(56));
                        let sub = if url.is_empty() {
                            ts
                        } else {
                            format!("{ts} · {url}")
                        };
                        let action = (!url.is_empty())
                            .then_some(Action::Command(BackendCommand::OpenUrl(url)));
                        DrawerRow::new(title, sub, action)
                    } else {
                        let media = m.media();
                        DrawerRow::new(
                            media
                                .map(|media| match media.title() {
                                    "" => media.suggested_file_name(),
                                    title => title.to_owned(),
                                })
                                .unwrap_or_else(|| m.pinned_strip_preview(48)),
                            format!(
                                "{} · {ts}",
                                media
                                    .map(|md| amounts::size(md.file.size, self.config.amounts))
                                    .unwrap_or_default()
                            ),
                            media.map(|md| {
                                Action::Command(BackendCommand::OpenMediaItem(md.clone()))
                            }),
                        )
                    }
                })
                .collect();
        }
        if items.len() >= SHARED_MEDIA_PAGE && !loading {
            d.footer = Some(DrawerRow::new(
                t!("drawer-load-more"),
                "",
                Some(Action::LoadMoreSharedMedia),
            ));
        }
        let members = self.store.chat_members_preview(chat_id, self.today(), &tz);
        if !members.is_empty() {
            d.members = Some((
                t!("drawer-members", count = members.len()),
                members
                    .into_iter()
                    .map(|m| MemberVm {
                        user_id: m.user_id,
                        initials: initials(&m.name, self.config.initials),
                        name: m.name,
                        status: m.status,
                        online: m.is_online,
                        role: m.role,
                    })
                    .collect(),
            ));
        }
        d
    }
}

#[cfg(test)]
mod tests;
