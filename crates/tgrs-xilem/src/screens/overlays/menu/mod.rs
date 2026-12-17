//! Main hamburger menu and keyboard/command guide overlays.

use tgrs_xilem_ui::{molecules::action_row::action_row, tokens::Theme};
use xilem::{
    WidgetView,
    masonry::{layout::Length, properties::types::CrossAxisAlignment},
    style::Style,
    view::{flex_col, label},
};

use crate::state::{ActiveOverlay, AppState, GuiCommand};

pub fn main_menu_body(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let me_chat_id = state.store.me();
    let open_chat_id = state.store.open_chat_id_i64();
    flex_col((
        action_row(
            "🔎  Search all chats".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.overlay = ActiveOverlay::GlobalSearch {
                    query: String::new(),
                    results: Vec::new(),
                };
            },
        ),
        action_row(
            "🔍  Find public chat (@username)".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.overlay = ActiveOverlay::FindChat {
                    query: String::new(),
                };
            },
        ),
        action_row(
            "👤  My Profile".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                if me_chat_id != 0 {
                    s.send(GuiCommand::LoadProfile(me_chat_id));
                    s.overlay = ActiveOverlay::Profile {
                        chat_id: me_chat_id,
                    };
                }
            },
        ),
        action_row(
            "🖥  Active Sessions".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::LoadSessions);
            },
        ),
        action_row(
            "💾  Storage & Cache".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::LoadStorage);
            },
        ),
        action_row(
            "⬇  Downloads".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.overlay = ActiveOverlay::Downloads;
            },
        ),
        action_row(
            "🚫  Blocked Users".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::LoadBlocked);
            },
        ),
        action_row(
            "🔒  Privacy & Security".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.send(GuiCommand::LoadPrivacy);
            },
        ),
        action_row(
            "🔔  Notifications & Sounds".to_owned(),
            None,
            theme,
            move |s: &mut AppState| {
                s.send(GuiCommand::LoadNotificationSettings(
                    (open_chat_id != 0).then_some(open_chat_id),
                ));
            },
        ),
        action_row(
            "❓  Help & Shortcuts".to_owned(),
            None,
            theme,
            |s: &mut AppState| {
                s.overlay = ActiveOverlay::CommandGuide;
            },
        ),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(6.0))
}

pub fn command_guide_body(theme: Theme) -> impl WidgetView<AppState> + use<> {
    let text = "\
tgrs-gui — Xilem graphical frontend for Telegram

• Sidebar: filter chats, switch Main / Archive, find @username, open Account drawers
• Chat header: Forum Topics, Pinned messages, Search, Profile, Chat actions
• Message card: ⋯ opens Message actions (Reply, Edit, React, Forward, Pin, Copy link, Open/Save media, Delete, Report)
• Composer: Enter sends; Attach uses XDG Desktop Portal FileChooser; Paste attaches clipboard files/images; Stickers opens Sticker picker; Silent toggles silent send
• Media & links: opened through XDG Desktop Portal (OpenURI)
• Shared config: ~/.config/tgrs/config.toml ([app], [tui], [gui], [telegram], [notifications], [media], [privacy])";

    label(text)
        .text_size(theme.typography.body)
        .color(theme.palette.text_primary)
}
