//! The folders rail, the chat list and a forum's topics, drawn from the session's
//! [`ChatListVm`](tgrs_app::session::view_model::chat_list::ChatListVm).

use tgrs_app::{
    session::{
        Action, Input, Menu,
        view_model::chat_list::{ArchiveVm, ChatRowVm, FolderVm, SignVm, TopicListVm},
    },
    theme::panels::Panel,
};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{
        avatar::{Avatar, Face, avatar, dot},
        badge::folder_badge,
        button::svg_icon_button,
        divider::v_divider,
        label::label,
        line::line,
        pointed::pointed,
        push_button::button,
        scrolled::scrolled,
        text_box::text_box,
    },
    classes::ClassExt,
    focus::focus_on,
    icons::svg_icon,
    molecules::chat_row::{ChatRow, Sign, SmallPicture, chat_row, chat_row_height},
    pointer_area::{AreaEvent, pointer_area},
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{
        FlexExt, ScrollDirection, ZStackExt, flex_col, flex_row, sized_box, transformed,
        virtual_scroll, zstack,
    },
};

use super::{Any, act, buttons::buttons, marks, titles};
use crate::state::AppState;

/// The folders with their unread counts, between the panel's buttons.
pub fn folders_rail_view(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let folders = state.chat_list.iter().flat_map(|list| &list.folders);
    let items: Vec<_> = folders.map(|folder| folder_tab(folder, theme)).collect();
    let items = flex_col(items)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(theme.spacing.folder_gap));
    let (above, below) = buttons(state, Panel::Folders, theme);
    let content = flex_col((above, scrolled(items).dims(Dim::Stretch).flex(1.0), below))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(theme.spacing.folder_list_gap))
        .padding(Padding::from_vh(
            Length::px(10.0),
            Length::px(theme.spacing.folder_x),
        ));
    zstack((
        super::decorations(
            state,
            tgrs_app::theme::decorations::Target::Folders,
            tgrs_app::theme::decorations::Layer::Behind,
        ),
        content,
        super::decorations(
            state,
            tgrs_app::theme::decorations::Target::Folders,
            tgrs_app::theme::decorations::Layer::Above,
        ),
    ))
    .background_color(theme.palette.bg)
}

/// A folder in the rail: its icon over its name, and how many of its chats are unread.
fn folder_tab(folder: &FolderVm, theme: Theme) -> impl WidgetView<AppState> + use<> {
    /// The height of the bar beside the open one.
    const BAR: f64 = 28.0;

    let (p, sizes) = (theme.palette, theme.spacing);
    let (fg, bg, glyph) = if folder.active {
        (p.folder_active, p.folder_active_bg, p.folder_active_icon)
    } else {
        (p.folder, p.bg, p.folder)
    };
    let icon = svg_icon(folder.icon.path(), glyph, sizes.folder_icon);
    // The icon is in the middle of this
    let icon = zstack((icon,)).dims((
        Length::px(sizes.folder_icon),
        Length::px(sizes.folder_icon_height),
    ));
    let face = theme.faces.folder;
    let face = if folder.active { face.bold() } else { face };
    let inside = flex_col((icon, line(folder.label, face, fg)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(sizes.folder_text_gap))
        .height(Dim::MaxContent);
    let class = if folder.active {
        "folder-active"
    } else {
        "folder"
    };
    let tab = button(inside, act(Action::SetFolder(folder.folder)))
        .with_class(class)
        .dims((Dim::Stretch, Length::px(sizes.folder_height)));
    // Pressed as well where these are over it
    let on_it = || {
        let width = sizes.folder_bar;
        let bar = (folder.active && width > 0.0).then(|| {
            let bar = sized_box(label(""))
                .background_color(p.accent_text)
                .corner_radius(Length::px(2.0))
                .dims((Length::px(width), Length::px(BAR)));
            let bar = transformed(bar).translate((-sizes.folder_x, 0.0));
            bar.alignment(UnitPoint::LEFT)
        });
        let count = (folder.unread > 0).then(|| {
            let fill = match (folder.active, folder.muted) {
                (true, _) => p.folder_badge_active,
                (false, true) => p.folder_badge_muted,
                (false, false) => p.folder_badge,
            };
            let count = folder_badge(folder.unread.to_string(), (fill, bg), theme);
            let ring = sizes.folder_badge_ring;
            let place = (
                ring - sizes.folder_badge_right,
                sizes.folder_badge_top - ring,
            );
            transformed(count)
                .translate(place)
                .alignment(UnitPoint::TOP_RIGHT)
        });
        zstack((bar, count)).dims((Dim::Stretch, Length::px(sizes.folder_height)))
    };
    pointed(tab, [on_it(), on_it()])
}

/// The chat list with its filter box, or the open forum's topics.
pub fn sidebar_view(state: &mut AppState, theme: Theme) -> Any {
    let list = state.chat_list.as_ref();
    if let Some(topics) = list.and_then(|list| list.topics.clone()) {
        let chats = list.map(|list| list.chats.clone()).unwrap_or_default();
        let topics = topics_view(state, topics, theme);
        if state.settings.theme.panels.topics_avatar_strip && !chats.is_empty() {
            let strip = avatar_strip(state, &chats, theme);
            return flex_row((strip, v_divider(theme), topics.flex(1.0)))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::ZERO)
                .boxed();
        }
        return topics.boxed();
    }
    let inside = list.and_then(|list| list.inside);
    let over = usize::from(list.is_some_and(|list| list.archive.is_some()));
    let rows = over + list.map_or(0, |list| list.chats.len());
    let chats = virtual_scroll(rows, move |state: &mut AppState, at: usize| {
        let archive = state
            .chat_list
            .as_ref()
            .and_then(|list| list.archive.as_ref());
        if let (0, Some(archive)) = (at, archive) {
            return archive_row(archive, theme).boxed();
        }
        let chat = at.checked_sub(over);
        let chat = chat.and_then(|at| state.chat_list.as_ref()?.chats.get(at).cloned());
        match chat {
            Some(chat) => chat_of_list(state, chat, theme).boxed(),
            None => sized_box(label(""))
                .height(Length::px(chat_row_height(&theme)))
                .boxed(),
        }
    })
    .direction(ScrollDirection::TopToBottom)
    .on_scroll(move |state: &mut AppState, range: std::ops::Range<usize>| {
        let rows = range.start.saturating_sub(over)..range.end.saturating_sub(over);
        for action in state.session.chats_shown(rows) {
            state.dispatch(action);
        }
        xilem::core::MessageResult::Nop
    });

    let head = match inside {
        Some(title) => head(
            titles(title, ("", theme.palette.text_secondary), 0.0, theme).boxed(),
            HEAD,
            Action::ToggleArchiveFolder,
            theme,
        )
        .boxed(),
        None => search_view(state, theme).boxed(),
    };
    let content = flex_col((head, chats.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO);
    zstack((
        super::decorations(
            state,
            tgrs_app::theme::decorations::Target::Chats,
            tgrs_app::theme::decorations::Layer::Behind,
        ),
        content,
        super::decorations(
            state,
            tgrs_app::theme::decorations::Target::Chats,
            tgrs_app::theme::decorations::Layer::Above,
        ),
    ))
    .background_color(theme.palette.surface)
    .boxed()
}

/// Horizontal chats/contacts bar when `[panels.chats] side` is `top` or `bottom`.
pub fn chats_bar_view(
    state: &mut AppState,
    side: tgrs_app::theme::panels::Side,
    theme: Theme,
) -> Option<Any> {
    let place = state.settings.theme.panels.get(Panel::Chats).clone();
    let topics = state.session.sidebar.forum_chat_id.is_some();
    if place.side != side || (!place.visible && !topics) {
        return None;
    }
    let chats = state.chat_list.as_ref()?.chats.clone();
    let search = sized_box(search_view(state, theme)).width(Length::px(220.0));
    let show_avatars = state.settings.theme.chat.avatars;
    let items: Vec<Any> = chats
        .iter()
        .map(|chat| {
            let cid = chat.chat_id;
            let av = show_avatars.then(|| {
                let pic = chat.avatar.as_deref().and_then(|path| state.photo(path));
                avatar(
                    Avatar {
                        face: match pic {
                            Some(p) => Face::Picture(p),
                            None => Face::Text(chat.initials.clone()),
                        },
                        colors: theme.palette.picture(chat.avatar_seed),
                        dot: dot(chat.online, theme),
                    },
                    34.0,
                    theme,
                )
            });
            let fg = if chat.selected {
                theme.palette.accent_fg
            } else {
                theme.palette.text_primary
            };
            let bg = if chat.selected {
                theme.palette.surface_selected
            } else {
                theme.palette.surface_elevated
            };
            let inner = flex_row((av, line(&chat.name, theme.faces.chat_name, fg)))
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(Length::px(8.0))
                .padding(Padding::from_vh(Length::px(6.0), Length::px(10.0)));
            button(inner, act(Action::OpenChat(cid)))
                .background_color(bg)
                .corner_radius(Length::px(theme.spacing.radius))
                .boxed()
        })
        .collect();
    let strip = xilem::view::portal(
        flex_row(items)
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(8.0)),
    )
    .must_fill(false);
    let content = flex_row((search, strip.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(8.0))
        .padding(Padding::horizontal(Length::px(8.0)));
    let layered = zstack((
        super::decorations(
            state,
            tgrs_app::theme::decorations::Target::Chats,
            tgrs_app::theme::decorations::Layer::Behind,
        ),
        content,
        super::decorations(
            state,
            tgrs_app::theme::decorations::Target::Chats,
            tgrs_app::theme::decorations::Layer::Above,
        ),
    ));
    Some(super::across(layered, Some(place.size), side, theme).boxed())
}

/// The height of what is over the chats.
const HEAD: f64 = 54.0;

/// The search box between the panel's buttons.
fn search_view(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let (left, right) = buttons(state, Panel::Chats, theme);
    let filter = text_box(
        state.session.sidebar.filter.clone(),
        t!("gui-search"),
        theme,
        |s: &mut AppState, val| s.dispatch(Action::SetChatFilter(val)),
    );
    let filter = focus_on(
        state.focus_request(Input::ChatFilter),
        // Only as high as its text, to be in the middle
        filter.with_class("search").height(Dim::MaxContent),
        |_: &mut AppState, _| (),
    )
    .tight()
    .hint(theme.faces.input);
    let sizes = theme.spacing;
    flex_row((left, filter.flex(1.0), right))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(sizes.search_gap))
        .padding(Padding {
            left: Length::px(sizes.search_left),
            right: Length::px(sizes.search_right),
            ..Padding::ZERO
        })
        .height(Length::px(HEAD))
}

/// Over a list that is shown instead of the chats: its `titles`, after the button that does
/// `leave`.
fn head(
    titles: Any,
    height: f64,
    leave: Action,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let back = svg_icon_button(Icon::Back.path(), false, theme, act(leave));
    flex_row((back, titles.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(theme.spacing.sm))
        .padding(Padding::horizontal(Length::px(10.0)))
        .height(Length::px(height))
}

/// The archive as a row over the chats.
fn archive_row(archive: &ArchiveVm, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let row = ChatRow {
        avatar: Some(Avatar {
            face: Face::Icon(Icon::FolderArchive.path(), theme.palette.accent_fg),
            colors: [theme.palette.archive; 2],
            dot: None,
        }),
        title: archive.name.to_owned(),
        snippet: archive.chats.clone(),
        bright: archive.unread_names.clone(),
        unread: i32::try_from(archive.unread).unwrap_or(i32::MAX),
        muted: true,
        ..ChatRow::default()
    };
    let show = act(Action::ToggleArchiveFolder);
    chat_row(row, theme, show)
}

/// The picture of `chat`.
fn picture_of(state: &mut AppState, chat: &ChatRowVm, theme: Theme) -> Avatar {
    let photo = chat.avatar.as_deref().and_then(|path| state.photo(path));
    Avatar {
        face: Face::of(photo, chat.initials.clone()),
        colors: theme.palette.picture(chat.avatar_seed),
        dot: dot(chat.online, theme),
    }
}

/// What stands for the media of a last message.
fn sign(state: &mut AppState, of: Option<&SignVm>) -> Option<Sign> {
    Some(match of? {
        SignVm::Icon(icon) => Sign::Icon(icon.path()),
        SignVm::Pictures(pictures) => {
            let pictures = pictures.iter().filter_map(|it| {
                Some(SmallPicture {
                    image: state.minithumbnail(&it.base64)?,
                    is_round: it.is_round,
                    play: it.is_video.then(|| Icon::Play.path()),
                })
            });
            let pictures: Vec<_> = pictures.collect();
            Sign::Pictures(Some(pictures).filter(|all| !all.is_empty())?)
        }
    })
}

/// One row of the chat list.
fn chat_of_list(
    state: &mut AppState,
    chat: ChatRowVm,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let chat_id = chat.chat_id;
    let avatar = theme.show_avatars.then(|| picture_of(state, &chat, theme));
    let row = ChatRow {
        author: chat.author,
        sign: sign(state, chat.sign.as_ref()),
        avatar,
        title: chat.name,
        kind: chat.kind.map(Icon::path),
        marks: marks(chat.read),
        time: chat.time,
        lead: chat.lead,
        snippet: chat.snippet,
        bright: Vec::new(),
        draft: chat.has_draft.then(|| t!("gui-draft").to_owned()),
        mentioned: chat.unread_mentions > 0,
        unread: chat.unread,
        muted: chat.muted,
        icon: chat.pinned.then(|| Icon::Pin.path()),
        selected: chat.selected,
    };
    let row = chat_row(row, theme, act(Action::OpenChat(chat_id)));
    pointer_area(row, move |state: &mut AppState, event| {
        if let AreaEvent::Menu(at) = event {
            state.open_menu(Menu::Chat { chat_id }, at);
        }
    })
}

/// The pictures of the chats, beside a forum's topics.
fn avatar_strip(
    state: &mut AppState,
    chats: &[ChatRowVm],
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let items: Vec<_> = chats
        .iter()
        .map(|chat| {
            let face = avatar(picture_of(state, chat, theme), 38.0, theme);
            let class = if chat.selected {
                "strip-chat-active"
            } else {
                "strip-chat"
            };
            button(face, act(Action::OpenChat(chat.chat_id)))
                .with_class(class)
                .dims((Length::px(46.0), Length::px(46.0)))
        })
        .collect();
    sized_box(
        scrolled(
            flex_col(items)
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(Length::px(4.0))
                .padding(Padding::from_vh(Length::px(6.0), Length::px(4.0))),
        )
        .dims(Dim::Stretch),
    )
    .width(Length::px(55.0))
}

fn topics_view(
    state: &mut AppState,
    vm: TopicListVm,
    theme: Theme,
) -> impl WidgetView<AppState> + use<> {
    let height = f64::from(state.settings.theme.panels.get(Panel::Header).size);
    let palette = theme.palette;
    let title = titles(
        &vm.title,
        (&vm.subtitle, palette.text_secondary),
        1.0,
        theme,
    );
    let header = head(title.boxed(), height, Action::CloseForumTopics, theme);
    let topic =
        |row: ChatRow, id: Option<i32>| chat_row(row, theme, act(Action::SelectTopic(id))).boxed();
    let all = ChatRow {
        avatar: Some(Avatar {
            face: Face::Icon(Icon::Topics.path(), palette.accent_text),
            colors: [palette.surface_elevated; 2],
            dot: None,
        }),
        title: t!("gui-all-messages").to_owned(),
        snippet: t!("gui-all-messages-hint").to_owned(),
        selected: vm.all_selected,
        ..ChatRow::default()
    };
    let mut rows: Vec<Any> = vec![topic(all, None)];
    rows.extend(vm.topics.into_iter().map(|of| {
        let row = ChatRow {
            avatar: Some(Avatar {
                face: Face::Text("#".to_owned()),
                colors: palette.picture(i64::from(of.topic_id)),
                dot: None,
            }),
            title: of.name,
            time: of.time,
            author: of.author,
            sign: sign(state, of.sign.as_ref()),
            lead: of.lead,
            snippet: of.snippet,
            unread: of.unread,
            muted: of.muted,
            selected: of.selected,
            ..ChatRow::default()
        };
        topic(row, Some(of.topic_id))
    }));
    let rows = flex_col(rows)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO);
    flex_col((header, scrolled(rows).dims(Dim::Stretch).flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .background_color(palette.surface)
}

#[cfg(test)]
mod tests;
