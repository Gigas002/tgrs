//! The folders rail, the chat list and a forum's topics, drawn from the session's
//! [`ChatListVm`](tgrs_app::session::view_model::chat_list::ChatListVm).

use tgrs_app::{
    session::{
        Action, Input, Menu,
        view_model::chat_list::{ChatRowVm, TopicListVm},
    },
    theme::panels::Panel,
};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{
        avatar::avatar_sized,
        badge::{badge, unread_colors},
        button::svg_icon_button,
        divider::{h_divider, separator, v_divider},
        label::{label, lettered, panel_subtitle, panel_title},
        text_box::text_box,
    },
    classes::ClassExt,
    focus::focus_on,
    icons::svg_icon,
    molecules::chat_row::{ChatRowProps, chat_row},
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{
        FlexExt, ScrollDirection, button, flex_col, flex_row, portal, sized_box, virtual_scroll,
    },
};

use super::buttons::buttons;
use crate::state::AppState;

/// The folders with their unread counts, between the panel's buttons.
pub fn folders_rail_view(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let vm = state.chat_list.as_ref();
    let items: Vec<_> = vm
        .map(|v| v.folders.clone())
        .unwrap_or_default()
        .into_iter()
        .map(|f| {
            let active = f.active;
            let folder = f.folder;
            let fg = if active {
                theme.palette.folder_active
            } else {
                theme.palette.folder
            };
            let count_pill = (f.unread > 0).then(|| {
                badge(
                    f.unread.to_string(),
                    unread_colors(false, !active, theme),
                    theme,
                )
            });
            let inner = flex_col((
                svg_icon(f.icon.path(), fg, 20.0),
                lettered(
                    f.label,
                    if active {
                        theme.faces.folder.bold()
                    } else {
                        theme.faces.folder
                    },
                )
                .color(fg),
                count_pill,
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(2.0));
            button(inner, move |s: &mut AppState| {
                s.dispatch(Action::SetFolder(folder))
            })
            .with_class(if active { "folder-active" } else { "folder" })
            .width(Dim::Stretch)
        })
        .collect();

    let items = flex_col(items)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(theme.spacing.xs));
    let (above, below) = buttons(state, Panel::Folders, theme);
    flex_col((
        above,
        portal(items)
            .constrain_horizontal(true)
            .dims(Dim::Stretch)
            .flex(1.0),
        below,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(10.0))
    .padding(Padding::from_vh(Length::px(10.0), Length::px(5.0)))
    .background_color(theme.palette.bg)
}

/// The chat list with its filter box, or the open forum's topics.
pub fn sidebar_view(state: &AppState, theme: Theme) -> Box<xilem::AnyWidgetView<AppState>> {
    if let Some(topics) = state.chat_list.as_ref().and_then(|v| v.topics.clone()) {
        let total = f64::from(state.settings.theme.panels.get(Panel::Chats).size);
        let chats = state
            .chat_list
            .as_ref()
            .map(|v| v.chats.as_slice())
            .unwrap_or_default();
        if state.settings.theme.panels.topics_avatar_strip && !chats.is_empty() {
            let strip = avatar_strip(chats, theme);
            let topics = topics_view(topics, (total - 57.0).max(120.0), theme);
            return flex_row((strip, v_divider(theme), topics.flex(1.0)))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::ZERO)
                .boxed();
        }
        return topics_view(topics, total, theme).boxed();
    }
    let sidebar_width = f64::from(state.settings.theme.panels.get(Panel::Chats).size);
    let chat_count = state.chat_list.as_ref().map_or(0, |v| v.chats.len());
    let chat_list = virtual_scroll(chat_count, move |s: &mut AppState, idx: usize| {
        let Some(c) = s.chat_list.as_ref().and_then(|v| v.chats.get(idx)) else {
            return sized_box(label("")).height(Length::px(62.0)).boxed();
        };
        let cid = c.chat_id;
        let props = ChatRowProps {
            id: c.avatar_seed,
            initials: c.initials.clone(),
            title: c.name.clone(),
            snippet: c.snippet.clone(),
            time: c.time.clone(),
            unread_count: c.unread,
            unread_mention_count: c.unread_mentions,
            read_icon: c.read.icon().map(Icon::path),
            is_muted: c.muted,
            is_pinned: c.pinned,
            is_selected: c.selected,
            is_online: c.online,
            draft_label: c.has_draft.then(|| t!("gui-draft").to_owned()),
            row_width: sidebar_width,
        };
        chat_row(
            props,
            theme,
            move |st: &mut AppState| {
                st.dispatch(Action::OpenChat(cid));
            },
            move |st: &mut AppState| {
                st.dispatch(Action::OpenMenu(Menu::Chat { chat_id: cid }));
            },
        )
        .boxed()
    })
    .direction(ScrollDirection::TopToBottom)
    .on_scroll(|s: &mut AppState, range: std::ops::Range<usize>| {
        if let Some(action) = s.session.chat_shown(range.end) {
            s.dispatch(action);
        }
        xilem::core::MessageResult::Nop
    });

    let (left, right) = buttons(state, Panel::Chats, theme);
    let top_bar = flex_row((
        left,
        focus_on(
            state.focus_request(Input::ChatFilter),
            text_box(
                state.session.sidebar.filter.clone(),
                t!("gui-search"),
                theme,
                |s: &mut AppState, val| s.dispatch(Action::SetChatFilter(val)),
            )
            .with_class("search"),
            |_: &mut AppState, _| (),
        )
        .flex(1.0),
        right,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(8.0))
    .padding(Padding::from_vh(Length::px(10.0), Length::px(12.0)));

    flex_col((top_bar, h_divider(theme), chat_list.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(0.0))
        .background_color(theme.palette.surface)
        .boxed()
}

fn avatar_strip(chats: &[ChatRowVm], theme: Theme) -> impl WidgetView<AppState> + use<> {
    let items: Vec<_> = chats
        .iter()
        .map(|c| {
            let cid = c.chat_id;
            let avatar = avatar_sized(
                c.initials.clone(),
                theme.palette.peer(c.avatar_seed),
                38.0,
                theme,
            );
            button(avatar, move |s: &mut AppState| {
                s.dispatch(Action::OpenChat(cid));
            })
            .with_class(if c.selected {
                "folder-active"
            } else {
                "folder"
            })
            .padding(Length::px(4.0))
        })
        .collect();
    sized_box(
        portal(
            flex_col(items)
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(Length::px(4.0))
                .padding(Padding::from_vh(Length::px(6.0), Length::px(4.0))),
        )
        .constrain_horizontal(true)
        .dims(Dim::Stretch),
    )
    .width(Length::px(56.0))
    .background_color(theme.palette.bg)
}

fn topics_view(vm: TopicListVm, width: f64, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let header = flex_row((
        svg_icon_button(Icon::Back.path(), false, theme, |s: &mut AppState| {
            s.dispatch(Action::CloseForumTopics);
        }),
        flex_col((
            panel_title(vm.title, theme),
            panel_subtitle(vm.subtitle, false, theme),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .flex(1.0),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(8.0))
    .padding(Padding::from_vh(Length::px(10.0), Length::px(10.0)));

    let row = move |id: i64, title: String, snippet: String| ChatRowProps {
        id,
        initials: "#".to_owned(),
        title,
        snippet,
        time: String::new(),
        unread_count: 0,
        unread_mention_count: 0,
        read_icon: None,
        is_muted: false,
        is_pinned: false,
        is_selected: false,
        is_online: false,
        draft_label: None,
        row_width: width,
    };
    let topic = move |props: ChatRowProps, id: Option<i32>| {
        let show = move |s: &mut AppState| s.dispatch(Action::SelectTopic(id));
        chat_row(props, theme, show, |_: &mut AppState| {}).boxed()
    };
    let all = ChatRowProps {
        is_selected: vm.all_selected,
        ..row(
            0,
            t!("gui-all-messages").to_owned(),
            t!("gui-all-messages-hint").to_owned(),
        )
    };
    let mut rows: Vec<Box<xilem::AnyWidgetView<AppState>>> = vec![topic(all, None)];
    rows.extend(vm.topics.into_iter().map(|t| {
        let props = ChatRowProps {
            time: t.time,
            unread_count: t.unread,
            is_muted: t.muted,
            is_selected: t.selected,
            ..row(i64::from(t.topic_id), t.name, t.snippet)
        };
        topic(props, Some(t.topic_id))
    }));

    flex_col((
        header,
        separator(theme),
        portal(
            flex_col(rows)
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::px(0.0)),
        )
        .flex(1.0),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(0.0))
    .background_color(theme.palette.surface)
}
