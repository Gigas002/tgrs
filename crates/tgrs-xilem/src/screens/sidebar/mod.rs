//! Vertical 68px Folders Rail and chat list sidebar screen.

use tgrs_core::model::{ChatFolderFilter, TdMessageSender, format_short_timestamp};
use tgrs_xilem_ui::{
    atoms::{badge::badge, button::svg_icon_button, divider::h_divider},
    classes::ClassExt,
    icons::Icon,
    molecules::chat_row::{ChatRowProps, chat_row},
    tokens::Theme,
};
use xilem::{
    FontWeight, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{
        FlexExt, ScrollDirection, button, flex_col, flex_row, label, sized_box, text_input,
        virtual_scroll,
    },
};

use crate::state::{ActiveOverlay, AppState, GuiCommand};

/// Official Telegram Desktop `68px` vertical Folders Rail (`#0E1621`) with `☰` Menu,
/// 6 folder filters, and per-folder unread count pills.
pub fn folders_rail_view(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let all_chats = state.store.chat_list();
    let archived_chats = state.store.archived_chat_list();
    let folder_unread = |folder: ChatFolderFilter| -> i32 {
        let list = if folder == ChatFolderFilter::Archived {
            &archived_chats
        } else {
            &all_chats
        };
        list.iter()
            .filter(|c| folder == ChatFolderFilter::Archived || folder.matches(c))
            .filter(|c| c.unread_count > 0 || c.is_marked_as_unread)
            .count() as i32
    };

    let items: Vec<_> = ChatFolderFilter::ALL
        .into_iter()
        .map(|folder| {
            let active = state.active_folder == folder;
            let unread = folder_unread(folder);
            let glyph = match folder {
                ChatFolderFilter::All => "💬",
                ChatFolderFilter::Unread => "●",
                ChatFolderFilter::Personal => "👤",
                ChatFolderFilter::Groups => "👥",
                ChatFolderFilter::Channels => "📢",
                ChatFolderFilter::Archived => "📦",
            };
            let fg = if active {
                theme.palette.accent_text
            } else {
                theme.palette.text_secondary
            };
            let count_pill = (unread > 0).then(|| {
                badge(
                    unread.to_string(),
                    if active {
                        theme.palette.badge_unread
                    } else {
                        theme.palette.badge_muted
                    },
                    theme.palette.accent_fg,
                    theme,
                )
            });
            let inner = flex_col((
                label(glyph).text_size(15.0).color(fg),
                label(folder.label())
                    .font(theme.font_family())
                    .text_size(10.0)
                    .weight(if active {
                        FontWeight::SEMI_BOLD
                    } else {
                        FontWeight::NORMAL
                    })
                    .color(fg),
                count_pill,
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(2.0));

            button(inner, move |s: &mut AppState| {
                if s.active_folder != folder {
                    s.active_folder = folder;
                    s.refresh_sidebar_cache();
                }
            })
            .with_class(if active {
                "icon-btn-active"
            } else {
                "folder-tab"
            })
            .corner_radius(Length::px(10.0))
            .padding(Padding::from_vh(Length::px(6.0), Length::px(4.0)))
            .width(Dim::Stretch)
        })
        .collect();

    flex_col((
        svg_icon_button(
            Icon::Menu,
            state.overlay == ActiveOverlay::MainMenu,
            |s: &mut AppState| {
                s.overlay = if s.overlay == ActiveOverlay::MainMenu {
                    ActiveOverlay::None
                } else {
                    ActiveOverlay::MainMenu
                };
            },
        ),
        flex_col(items)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(4.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(10.0))
    .padding(Padding::from_vh(Length::px(10.0), Length::px(5.0)))
    .background_color(theme.palette.bg)
}

pub fn sidebar_view(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let open_chat_id = state.store.open_chat_id_i64();
    let sidebar_width = state.settings.gui.sidebar_width;
    let chat_count = state.cached_chats.len();

    let chat_list = virtual_scroll(chat_count, move |s: &mut AppState, idx: usize| {
        let Some(c) = s.cached_chats.get(idx) else {
            return sized_box(label("")).height(Length::px(62.0)).boxed();
        };
        let cid = c.chat_id;
        let me_id = s.store.me();
        let draft = s.store.draft(cid, None);
        let (last_text, last_time, read_check) = c
            .last_message
            .as_ref()
            .map(|m| {
                let is_out = matches!(m.sender(), TdMessageSender::User(uid) if uid == me_id);
                let check = if is_out {
                    if c.last_read_outbox_message_id.is_some_and(|r| r >= m.id()) {
                        "✓✓ "
                    } else {
                        "✓ "
                    }
                } else {
                    ""
                };
                (
                    m.pinned_strip_preview(24),
                    format_short_timestamp(m.timestamp()),
                    check,
                )
            })
            .unwrap_or_default();
        let props = ChatRowProps {
            id: cid,
            title: c.chat_name.clone(),
            snippet: if !draft.is_empty() {
                draft.clone()
            } else {
                last_text
            },
            time: last_time,
            unread_count: c.unread_count,
            unread_mention_count: c.unread_mention_count,
            read_check,
            is_muted: c.is_muted,
            is_pinned: c.is_pinned,
            is_selected: cid == open_chat_id,
            is_online: c.is_online,
            has_draft: !draft.is_empty(),
            row_width: sidebar_width,
        };
        chat_row(
            props,
            theme,
            move |st: &mut AppState| {
                let prev = st.store.open_chat_id_i64();
                if prev != 0 && prev != cid {
                    let prev_draft = st.composer_text.clone();
                    st.send(GuiCommand::SaveDraft {
                        chat_id: prev,
                        text: prev_draft,
                    });
                }
                st.composer_text = st.store.draft(cid, None);
                st.inline_query = None;
                st.reply_to = None;
                st.editing_message_id = None;
                st.selected_messages.clear();
                st.highlighted_message_id = None;
                st.pinned_index = 0;
                st.reply_returns.clear();
                st.clear_chat_previews();
                st.timeline_jump_to = Some(0);
                st.send(GuiCommand::OpenChat(cid));
            },
            move |st: &mut AppState| {
                st.overlay = ActiveOverlay::ChatActions { chat_id: cid };
            },
        )
        .boxed()
    })
    .direction(ScrollDirection::TopToBottom);

    let top_bar = flex_row((
        text_input(state.chat_filter.clone(), |s: &mut AppState, val| {
            s.chat_filter = val;
            s.refresh_sidebar_cache();
        })
        .font(theme.font_family())
        .placeholder("Search")
        .background_color(theme.palette.surface_elevated)
        .corner_radius(Length::px(18.0))
        .padding(Padding::from_vh(Length::px(7.0), Length::px(14.0)))
        .flex(1.0),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(8.0))
    .padding(Padding::from_vh(Length::px(10.0), Length::px(12.0)));

    flex_col((top_bar, h_divider(theme), chat_list.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(0.0))
        .background_color(theme.palette.surface)
}
