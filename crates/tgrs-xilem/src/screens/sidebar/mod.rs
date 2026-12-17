//! Chat list sidebar screen with search bar, folder tabs, and virtualized chat rows.

use tgrs_core::model::{ChatFolderFilter, format_short_timestamp};
use tgrs_xilem_ui::{
    atoms::{button::svg_icon_button, divider::h_divider, folder_tab::folder_tab},
    icons::Icon,
    molecules::chat_row::{ChatRowProps, chat_row},
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{
        layout::Length,
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{
        FlexExt, ScrollDirection, flex_col, flex_row, label, sized_box, text_input, virtual_scroll,
    },
};

use crate::state::{ActiveOverlay, AppState, GuiCommand};

pub fn sidebar_view(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let open_chat_id = state.store.open_chat_id_i64();
    let sidebar_width = state.settings.gui.sidebar_width;
    let chat_count = state.cached_chats.len();

    // Virtualized sidebar: only the ~15 visible rows are instantiated & laid out,
    // keeping scrolling instant even on real accounts with hundreds of chats.
    let chat_list = virtual_scroll(chat_count, move |s: &mut AppState, idx: usize| {
        let Some(c) = s.cached_chats.get(idx) else {
            return sized_box(label("")).height(Length::px(60.0)).boxed();
        };
        let cid = c.chat_id;
        let draft = s.store.draft(cid, None);
        let (last_text, last_time) = c
            .last_message
            .as_ref()
            .map(|m| {
                (
                    m.pinned_strip_preview(24),
                    format_short_timestamp(m.timestamp()),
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

    // Telegram Desktop single-row sidebar header: ☰ SVG menu + rounded Search pill.
    let top_bar = flex_row((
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

    // Telegram Desktop folder strip with 2px active underline.
    let folder_tabs_vec: Vec<_> = ChatFolderFilter::ALL
        .into_iter()
        .map(|folder| {
            let active = state.active_folder == folder;
            folder_tab(
                folder.label().to_owned(),
                active,
                theme,
                move |s: &mut AppState| {
                    if s.active_folder != folder {
                        s.active_folder = folder;
                        s.refresh_sidebar_cache();
                    }
                },
            )
        })
        .collect();
    let folder_tabs = flex_row(folder_tabs_vec)
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(2.0))
        .padding(Padding::from_vh(Length::px(0.0), Length::px(8.0)));

    flex_col((top_bar, folder_tabs, h_divider(theme), chat_list.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(0.0))
        .background_color(theme.palette.surface)
}
