//! Modal and side-drawer overlays, grouped by domain.

pub mod account;
pub mod actions;
pub mod media;
pub mod menu;

use tgrs_xilem_ui::molecules::modal_shell::modal_shell;
use xilem::WidgetView;

use crate::state::{ActiveOverlay, AppState};

pub fn overlay_view(state: &mut AppState) -> Option<impl WidgetView<AppState> + use<>> {
    let theme = state.theme;
    let overlay = state.overlay.clone();
    if matches!(overlay, ActiveOverlay::None) {
        return None;
    }

    let (title, subtitle, body): (String, Option<String>, Box<xilem::AnyWidgetView<AppState>>) =
        match overlay {
            ActiveOverlay::None => return None,
            ActiveOverlay::MainMenu => (
                "Telegram".to_owned(),
                state
                    .store
                    .my_name()
                    .or_else(|| Some("Account & Settings".to_owned())),
                menu::main_menu_body(state, theme).boxed(),
            ),
            ActiveOverlay::MessageActions {
                chat_id,
                message_id,
            } => (
                "Message actions".to_owned(),
                Some(format!("Message #{message_id}")),
                actions::message_actions_body(state, chat_id, message_id, theme).boxed(),
            ),
            ActiveOverlay::ChatActions { chat_id } => {
                let name = state
                    .store
                    .chat_state(chat_id)
                    .map(|c| c.title)
                    .unwrap_or_else(|| format!("Chat {chat_id}"));
                (
                    "Chat actions".to_owned(),
                    Some(name),
                    actions::chat_actions_body(state, chat_id, theme).boxed(),
                )
            }
            ActiveOverlay::ForwardPicker {
                from_chat_id,
                message_ids,
                filter,
                send_copy,
            } => (
                if message_ids.len() == 1 {
                    "Forward message".to_owned()
                } else {
                    format!("Forward {} messages", message_ids.len())
                },
                Some("Select a destination chat".to_owned()),
                actions::forward_picker_body(
                    state,
                    from_chat_id,
                    message_ids,
                    filter,
                    send_copy,
                    theme,
                )
                .boxed(),
            ),
            ActiveOverlay::ReactionPicker {
                chat_id,
                message_id,
                emojis,
            } => (
                "Add reaction".to_owned(),
                None,
                actions::reaction_picker_body(chat_id, message_id, emojis, theme).boxed(),
            ),
            ActiveOverlay::StickerPicker { sets, active_set } => (
                "Stickers".to_owned(),
                active_set.as_ref().map(|s| s.title.clone()),
                media::sticker_picker_body(
                    state,
                    state.store.open_chat_id_i64(),
                    sets,
                    active_set,
                    theme,
                )
                .boxed(),
            ),
            ActiveOverlay::SendAsPrompt { paths, caption } => (
                "Send media".to_owned(),
                Some(format!("{} file(s) selected", paths.len())),
                actions::send_as_body(paths, caption, theme).boxed(),
            ),
            ActiveOverlay::SearchMessages { query, results } => (
                "Search messages".to_owned(),
                state.store.name_of_open_chat_id(),
                media::search_messages_body(query, results, theme).boxed(),
            ),
            ActiveOverlay::GlobalSearch { query, results } => (
                "Search all chats".to_owned(),
                Some("Global message search".to_owned()),
                media::global_search_body(query, results, theme).boxed(),
            ),
            ActiveOverlay::PinnedMessages { messages } => (
                "Pinned messages".to_owned(),
                Some(format!("{} pinned", messages.len())),
                media::pinned_messages_body(messages, theme).boxed(),
            ),
            ActiveOverlay::Topics => (
                "Forum topics".to_owned(),
                state.store.name_of_open_chat_id(),
                media::topics_body(state, theme).boxed(),
            ),
            ActiveOverlay::Profile { chat_id } => (
                "Profile".to_owned(),
                None,
                account::profile_body(state, chat_id, theme).boxed(),
            ),
            ActiveOverlay::EditProfile {
                first_name,
                last_name,
                bio,
                username,
            } => (
                "Edit profile".to_owned(),
                None,
                account::edit_profile_body(first_name, last_name, bio, username, theme).boxed(),
            ),
            ActiveOverlay::Sessions { sessions } => (
                "Active sessions".to_owned(),
                Some(format!("{} devices", sessions.len())),
                account::sessions_body(sessions, theme).boxed(),
            ),
            ActiveOverlay::Storage { usage } => (
                "Storage & cache".to_owned(),
                None,
                account::storage_body(usage, theme).boxed(),
            ),
            ActiveOverlay::Downloads => (
                "Downloads".to_owned(),
                None,
                media::downloads_body(state, theme).boxed(),
            ),
            ActiveOverlay::BlockedList { blocked } => (
                "Blocked users & chats".to_owned(),
                Some(format!("{} blocked", blocked.len())),
                account::blocked_body(blocked, theme).boxed(),
            ),
            ActiveOverlay::PrivacySettings { settings } => (
                "Privacy settings".to_owned(),
                None,
                account::privacy_body(settings, theme).boxed(),
            ),
            ActiveOverlay::NotificationSettings { settings } => (
                "Notification settings".to_owned(),
                None,
                account::notification_settings_body(settings, theme).boxed(),
            ),
            ActiveOverlay::Report {
                chat_id,
                message_id,
                comment,
            } => (
                "Report".to_owned(),
                Some("Report spam or abuse to Telegram".to_owned()),
                actions::report_body(chat_id, message_id, comment, theme).boxed(),
            ),
            ActiveOverlay::FindChat { query } => (
                "Find public chat".to_owned(),
                Some("Enter a @username".to_owned()),
                account::find_chat_body(query, theme).boxed(),
            ),
            ActiveOverlay::CommandGuide => (
                "tgrs-gui Guide".to_owned(),
                Some("Full TUI parity in Xilem GUI".to_owned()),
                menu::command_guide_body(theme).boxed(),
            ),
        };

    Some(modal_shell(
        title,
        subtitle,
        body,
        theme,
        |s: &mut AppState| {
            s.overlay = ActiveOverlay::None;
        },
    ))
}
