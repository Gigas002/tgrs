//! The folders rail, the chat list and a forum's topics, drawn from the session's
//! [`ChatListVm`](tgrs_app::session::view_model::chat_list::ChatListVm).

use tgrs_app::{
    session::{Action, Input, Menu, Open, view_model::chat_list::TopicListVm},
    theme::panels::Panel,
};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_xilem_ui::atoms::label::label;
use tgrs_xilem_ui::{
    atoms::{badge::badge, button::svg_icon_button, divider::h_divider, label::heading_label},
    classes::ClassExt,
    focus::focus_on,
    icons::svg_icon,
    molecules::chat_row::{ChatRowProps, chat_row},
    tokens::{Theme, font::font_family},
};
use xilem::{
    FontWeight, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{
        FlexExt, ScrollDirection, button, flex_col, flex_row, portal, sized_box, text_input,
        virtual_scroll,
    },
};

use crate::state::AppState;

/// The 68 px folders rail: the menu button and the folders with their unread counts.
pub fn folders_rail_view(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let vm = state.chat_list.as_ref();
    let menu_open = vm.is_some_and(|v| v.menu_open);
    let items: Vec<_> = vm
        .map(|v| v.folders.clone())
        .unwrap_or_default()
        .into_iter()
        .map(|f| {
            let active = f.active;
            let folder = f.folder;
            let fg = if active {
                theme.palette.accent_text
            } else {
                theme.palette.text_secondary
            };
            let count_pill = (f.unread > 0).then(|| {
                badge(
                    f.unread.to_string(),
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
                svg_icon(f.icon.svg(), fg, 20.0),
                label(f.label)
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
                s.dispatch(Action::SetFolder(folder))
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
        svg_icon_button(Icon::Menu.svg(), menu_open, theme, |s: &mut AppState| {
            s.dispatch(Action::Open(Open::MainMenu));
        }),
        flex_col(items)
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(4.0)),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(10.0))
    .padding(Padding::from_vh(Length::px(10.0), Length::px(5.0)))
    .background_color(theme.palette.bg)
}

/// The chat list with its filter box, or the open forum's topics.
pub fn sidebar_view(state: &AppState, theme: Theme) -> Box<xilem::AnyWidgetView<AppState>> {
    if let Some(topics) = state.chat_list.as_ref().and_then(|v| v.topics.clone()) {
        return topics_view(
            topics,
            f64::from(state.settings.theme.panels.get(Panel::Chats).size),
            theme,
        )
        .boxed();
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
            read_check: c.read.prefix(),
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

    let top_bar = flex_row((focus_on(
        state.focus_request(Input::ChatFilter),
        text_input(
            state.session.sidebar.filter.clone(),
            |s: &mut AppState, val| s.dispatch(Action::SetChatFilter(val)),
        )
        .font(font_family())
        .placeholder(t!("gui-search"))
        .background_color(theme.palette.surface_elevated)
        .corner_radius(Length::px(18.0))
        .padding(Padding::from_vh(Length::px(7.0), Length::px(14.0))),
        |_: &mut AppState, _| (),
    )
    .flex(1.0),))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(8.0))
    .padding(Padding::from_vh(Length::px(10.0), Length::px(12.0)));

    flex_col((top_bar, h_divider(theme), chat_list.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(0.0))
        .background_color(theme.palette.surface)
        .boxed()
}

fn topics_view(vm: TopicListVm, width: f64, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let header = flex_row((
        svg_icon_button(Icon::Back.svg(), false, theme, |s: &mut AppState| {
            s.dispatch(Action::CloseForumTopics);
        }),
        flex_col((
            heading_label(vm.title, theme),
            label(vm.subtitle)
                .text_size(theme.typography.small)
                .color(theme.palette.text_secondary),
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
        read_check: "",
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
        h_divider(theme),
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
