//! What the chat pane shows, from its state and the store, for the list's area: the title,
//! the pinned strip, and the messages the list can reach, laid out for its width.

use ratatui::layout::Rect;
use tgrs_app::session::{Action as SessionAction, Open};
use tgrs_assets::Icon;
use tgrs_i18n::t;

use super::ChatWindow;
use crate::{
    app::action::Action,
    ui::component_name::ComponentName,
    widgets::message::{self, MessageRow},
};

/// The chat pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatVm {
    /// The pane's title.
    pub title: Title,
    /// Whether the pane is focused.
    pub focused: bool,
    /// What to say when no chat is open.
    pub empty: Option<String>,
    /// The pinned strip, when the chat has pinned messages.
    pub pins: Option<Pins>,
    /// The messages laid out, oldest first: the ones the list can reach.
    pub messages: Vec<message::Props>,
    /// Official sponsored message shown at the bottom of a public channel.
    pub sponsored: Option<SponsoredCard>,
    /// Which of the chat's messages is the first laid out.
    pub first_laid_out: usize,
    /// The row under the messages while older ones load.
    pub loading: Option<String>,
}

/// Official Telegram sponsored message displayed at the bottom of a channel pane.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SponsoredCard {
    /// "Sponsored" or "Recommended".
    pub badge: String,
    /// Title of the sponsored message.
    pub title: String,
    /// Body text of the sponsored message.
    pub body: String,
    /// Action label and optional URL.
    pub action: String,
    /// Keyboard hint for opening the CTA or disclosure info.
    pub hint: String,
}

/// The pane's title: the open chat, or `Chat`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Title {
    /// No chat is open.
    Plain(String),
    /// The open chat.
    Chat {
        /// Its kind's icon.
        icon: Option<String>,
        /// Its name.
        name: String,
        /// The open topic's icon and name.
        topic: Option<(String, String)>,
        /// What they're doing, which takes the status' place.
        activity: Option<String>,
        /// Their status, like `online`.
        status: Option<String>,
    },
}

/// The pinned strip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pins {
    /// Its label.
    pub label: String,
    /// How to browse them.
    pub hint: String,
    /// The latest pinned message, and how many more there are.
    pub preview: String,
}

/// Whether the open chat has pinned messages, which take a strip on top.
pub fn has_pins(window: &ChatWindow) -> bool {
    !window
        .app_context
        .store()
        .open_chat_pinned_snapshot()
        .is_empty()
}

/// What `window` shows, its messages laid out for `list`, the list's area.
pub fn build(window: &ChatWindow, list: Rect) -> ChatVm {
    let app_context = &window.app_context;
    let store = app_context.store();
    let empty = (store.open_chat_id().as_i64() == 0).then(|| t!("tui-chat-empty").to_owned());
    let loading = store.is_history_loading();
    let (messages, first_laid_out) = if empty.is_some() {
        (Vec::new(), window.message_list.len())
    } else {
        laid_out(window, list, loading)
    };
    let sponsored = empty.is_none().then(|| sponsored_card(window)).flatten();
    ChatVm {
        title: title(window),
        focused: window.focused,
        empty,
        pins: has_pins(window).then(|| pins(window)),
        messages,
        sponsored,
        first_laid_out,
        loading: loading.then(|| t!("tui-chat-loading").to_owned()),
    }
}

fn sponsored_card(window: &ChatWindow) -> Option<SponsoredCard> {
    let session = window.app_context.session();
    let msg = session.timeline.sponsored.first()?;
    let badge = if msg.is_recommended {
        t!("chat-view-recommended-badge")
    } else {
        t!("chat-view-sponsored-badge")
    };
    let action_label = if msg.button_text.trim().is_empty() {
        t!("chat-view-sponsored-open")
    } else {
        msg.button_text.as_str()
    };
    let action = if msg.has_url() {
        format!("[{action_label}] {}", msg.sponsor_url)
    } else {
        format!("[{action_label}]")
    };
    Some(SponsoredCard {
        badge: badge.to_owned(),
        title: msg.title.clone(),
        body: msg.body.clone(),
        action,
        hint: t!("tui-chat-sponsored-hint").to_owned(),
    })
}

/// The messages the list can reach from its offset (or the selection), each taking at
/// least one row, and which is the first of them.
fn laid_out(window: &ChatWindow, list: Rect, loading: bool) -> (Vec<message::Props>, usize) {
    let app_context = &window.app_context;
    let store = app_context.store();
    let messages = &window.message_list;
    let (reply_to, group_gap, revealed_spoilers) = {
        let session = app_context.session();
        (
            session.composer.reply_to.as_ref().map(|(id, _)| *id),
            session.config().group_gap,
            session.timeline.revealed_spoilers.clone(),
        )
    };
    let me = store.me();
    let last_read_inbox = store.last_read_inbox_message_id();
    let first_unread = (last_read_inbox != 0)
        .then(|| {
            messages
                .iter()
                .position(|m| m.sender_id() != me && m.id() > last_read_inbox)
        })
        .flatten();
    let selected = window.message_list_state.selected();
    // Every item, newest first in the list widget: the loading row, then the messages
    let item_count = messages.len() + usize::from(loading);
    let reach = window
        .message_list_state
        .offset()
        .max(selected.map_or(0, |i| item_count.saturating_sub(1).saturating_sub(i)))
        + usize::from(list.height)
        + 1;
    let first_laid_out = item_count.saturating_sub(reach).min(messages.len());
    let props = messages
        .iter()
        .enumerate()
        .skip(first_laid_out)
        .map(|(index, entry)| {
            let previous = index.checked_sub(1).and_then(|index| messages.get(index));
            let next = messages.get(index + 1);
            let row = MessageRow {
                show_header: message::starts_author_group(previous, entry, group_gap),
                bottom_gap: next
                    .is_none_or(|next| message::starts_author_group(Some(entry), next, group_gap)),
                new_day: message::starts_new_day(previous, entry),
                first_unread: first_unread == Some(index),
                selected: selected == Some(index),
                reply_target: reply_to == Some(entry.id()),
                preview_rows: ChatWindow::preview_rows(app_context.media(), entry),
                spoiler_revealed: revealed_spoilers.contains(&entry.id()),
            };
            message::props(entry, row, app_context, list.width)
        })
        .collect();
    (props, first_laid_out)
}

/// ` 👥 Name · status ` or ` 👥 Name › 💬 Topic `, like concord's channel pane title.
fn title(window: &ChatWindow) -> Title {
    let store = window.app_context.store();
    let Some(name) = store.name_of_open_chat_id() else {
        return Title::Plain(t!("tui-chat-chat").to_owned());
    };
    // Like Telegram, what they're doing takes the status' place
    let activity = store.open_chat_activity(window.app_context.now());
    let status =
        store.open_chat_user_status(window.app_context.today(), &jiff::tz::TimeZone::system());
    let marked = window.app_context.session().timeline.selected.len();
    Title::Chat {
        icon: store.open_chat_kind().map(|kind| kind.icon().to_owned()),
        name,
        topic: store
            .open_topic()
            .map(|topic| (topic.icon().to_owned(), topic.name)),
        activity: if marked > 0 {
            Some(t!("tui-chat-selected-short", count = marked))
        } else {
            activity.as_ref().map(|activity| activity.to_string())
        },
        status: (marked == 0 && activity.is_none() && !status.trim().is_empty())
            .then(|| status.trim().to_owned()),
    }
}

/// The pinned strip: the keys that open the pinned messages, and the latest one.
fn pins(window: &ChatWindow) -> Pins {
    use std::collections::BTreeSet;
    // Chords from the merged `[chat]` keymap that open the pinned popup
    let keys = window.app_context.keymap_config().get_key_of_single_action(
        ComponentName::Chat,
        Action::Session(SessionAction::Open(Open::PinnedMessages)),
    );
    let labels: BTreeSet<String> = keys.into_iter().map(|e| e.to_string()).collect();
    let open_keys = if labels.is_empty() {
        "Shift+Tab".to_string()
    } else {
        labels.into_iter().collect::<Vec<_>>().join(" / ")
    };
    let pinned = window.app_context.store().open_chat_pinned_snapshot();
    let preview = match pinned.first() {
        None => String::new(),
        Some(latest) => {
            let preview = latest.pinned_strip_preview(200);
            if pinned.len() > 1 {
                t!(
                    "tui-chat-pinned-more",
                    preview = preview,
                    count = pinned.len() - 1
                )
            } else {
                preview
            }
        }
    };
    Pins {
        label: t!("tui-chat-pinned", icon = Icon::Pin.glyph()),
        hint: t!("tui-chat-to-browse", keys = open_keys),
        preview: if preview.is_empty() {
            t!("tui-chat-no-preview").to_owned()
        } else {
            preview
        },
    }
}

#[cfg(test)]
mod tests;
