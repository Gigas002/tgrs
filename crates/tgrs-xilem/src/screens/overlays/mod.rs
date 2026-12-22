//! The side panel. Xilem draws no popovers, so the open menu and the emoji/sticker/GIF
//! picker show here too; otherwise the open overlay's
//! [`DrawerVm`].

use tgrs_app::session::{
    Action,
    view_model::{
        composer::PickerVm,
        drawer::{DrawerTab, DrawerVm},
        menu::MenuVm,
    },
};
use tgrs_xilem_ui::{
    atoms::{
        avatar::{avatar_color, avatar_sized},
        button::chip_button,
        label::{heading_label, muted_label},
    },
    molecules::{action_row::action_row, modal_shell::modal_shell},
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
        FlexExt, ObjectFit, button, flex_col, flex_row, image, label, portal, sized_box, text_input,
    },
};

use tgrs_app::session::composer::PickerTab;

use crate::state::AppState;

type Any = Box<xilem::AnyWidgetView<AppState>>;

fn act(action: Action) -> impl Fn(&mut AppState) + Send + Sync + 'static {
    move |s: &mut AppState| s.dispatch(action.clone())
}

fn chips(tabs: Vec<DrawerTab>, theme: Theme) -> impl WidgetView<AppState> + use<> {
    flex_row(
        tabs.into_iter()
            .map(|t| chip_button(t.label, t.active, theme, act(t.action)))
            .collect::<Vec<_>>(),
    )
    .gap(Length::px(4.0))
}

/// A picture tile: the decoded picture, or `fallback` until it is there.
fn tile(
    s: &mut AppState,
    path: Option<&std::path::Path>,
    fallback: String,
    size: f64,
    action: Option<Action>,
    theme: Theme,
) -> Any {
    let brush = path.and_then(|p| s.image(p));
    let content: Any = match brush {
        Some(b) => sized_box(image(b).fit(ObjectFit::Cover))
            .width(Length::px(size))
            .height(Length::px(size))
            .boxed(),
        None => sized_box(muted_label(fallback, theme))
            .width(Length::px(size))
            .height(Length::px(size))
            .boxed(),
    };
    match action {
        Some(a) => button(content, act(a))
            .padding(Length::px(0.0))
            .corner_radius(Length::px(6.0))
            .boxed(),
        None => content,
    }
}

/// The side panel, when something is open.
pub fn side_panel(state: &mut AppState) -> Option<Any> {
    let theme = state.theme;
    if let Some(menu) = state.session.menu_vm(None) {
        return Some(menu_panel(menu, theme));
    }
    if let Some(picker) = state.session.composer_vm().picker {
        return Some(picker_panel(state, picker, theme));
    }
    let drawer = state.session.drawer_vm()?;
    Some(drawer_panel(state, drawer, theme))
}

fn menu_panel(vm: MenuVm, theme: Theme) -> Any {
    let reactions = (!vm.reactions.is_empty()).then(|| {
        flex_row(
            vm.reactions
                .into_iter()
                .map(|(emoji, action)| chip_button(emoji.to_owned(), false, theme, act(action)))
                .collect::<Vec<_>>(),
        )
        .gap(Length::px(4.0))
    });
    let items: Vec<Any> = vm
        .items
        .into_iter()
        .map(|item| {
            let text = label(item.label)
                .font(theme.font_family())
                .text_size(theme.typography.body)
                .color(if item.danger {
                    theme.palette.danger
                } else {
                    theme.palette.text_primary
                });
            button(text, act(item.action))
                .padding(Padding::from_vh(Length::px(7.0), Length::px(12.0)))
                .boxed()
        })
        .collect();
    modal_shell(
        "Actions".to_owned(),
        None,
        portal(
            flex_col((
                reactions,
                flex_col(items)
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(Length::px(2.0)),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(8.0)),
        ),
        theme,
        act(Action::CloseMenu),
    )
    .boxed()
}

fn picker_panel(state: &mut AppState, vm: PickerVm, theme: Theme) -> Any {
    let tabs = flex_row(
        vm.tabs
            .into_iter()
            .map(|t| {
                chip_button(
                    t.label.to_owned(),
                    t.active,
                    theme,
                    act(Action::SetPickerTab(t.tab)),
                )
            })
            .collect::<Vec<_>>(),
    )
    .gap(Length::px(4.0));
    let body: Any = match vm.tab {
        PickerTab::Emoji => flex_row(
            vm.emojis
                .iter()
                .map(|&e| {
                    chip_button(
                        e.to_owned(),
                        false,
                        theme,
                        act(Action::InsertText(e.to_owned())),
                    )
                })
                .collect::<Vec<_>>(),
        )
        .gap(Length::px(4.0))
        .boxed(),
        PickerTab::Gifs => flex_col((
            muted_label(vm.gif_hint.to_owned(), theme),
            flex_col(
                vm.gif_topics
                    .into_iter()
                    .map(|(topic, text)| {
                        action_row(
                            text,
                            None,
                            theme,
                            act(Action::StartGifQuery(topic.to_owned())),
                        )
                    })
                    .collect::<Vec<_>>(),
            )
            .cross_axis_alignment(CrossAxisAlignment::Stretch),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(6.0))
        .boxed(),
        PickerTab::Stickers => {
            let sets = flex_row(
                vm.sets
                    .into_iter()
                    .map(|s| {
                        chip_button(s.title, s.active, theme, act(Action::OpenStickerSet(s.id)))
                    })
                    .collect::<Vec<_>>(),
            )
            .gap(Length::px(4.0));
            let stickers: Vec<Any> = vm
                .stickers
                .into_iter()
                .map(|st| {
                    let action = Action::SendSticker(st.sticker.clone());
                    tile(
                        state,
                        st.image.as_deref(),
                        st.emoji,
                        68.0,
                        Some(action),
                        theme,
                    )
                })
                .collect();
            flex_col((sets, flex_row(stickers).gap(Length::px(4.0))))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::px(6.0))
                .boxed()
        }
    };
    modal_shell(
        "Emoji, stickers & GIFs".to_owned(),
        None,
        portal(
            flex_col((tabs, body))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::px(8.0)),
        ),
        theme,
        act(Action::TogglePicker),
    )
    .boxed()
}

fn drawer_panel(state: &mut AppState, d: DrawerVm, theme: Theme) -> Any {
    let profile = d.profile.map(|p| {
        flex_col((
            avatar_sized(p.initials, avatar_color(p.chat_id), 72.0, theme),
            heading_label(p.name, theme),
            (!p.status.is_empty()).then(|| muted_label(p.status, theme)),
            flex_col(
                p.fields
                    .into_iter()
                    .map(|(name, value)| muted_label(format!("{name}: {value}"), theme))
                    .collect::<Vec<_>>(),
            )
            .cross_axis_alignment(CrossAxisAlignment::Start),
            chips(p.buttons, theme),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0))
    });
    let tabs = (!d.tabs.is_empty()).then(|| chips(d.tabs, theme));
    let lines = (!d.lines.is_empty()).then(|| {
        flex_col(
            d.lines
                .into_iter()
                .map(|l| muted_label(l, theme))
                .collect::<Vec<_>>(),
        )
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(4.0))
    });
    let input = d.input.map(|i| {
        let value = state.session.overlay.input().unwrap_or_default().to_owned();
        flex_col((
            text_input(value, |s: &mut AppState, val| {
                s.dispatch(Action::SetOverlayInput(val));
            })
            .font(theme.font_family())
            .placeholder(i.placeholder)
            .on_enter(|s: &mut AppState, _| s.dispatch(Action::SubmitOverlay)),
            (!i.hint.is_empty()).then(|| muted_label(i.hint.to_owned(), theme)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(4.0))
    });
    let notice = d.notice.map(|n| muted_label(n, theme));
    let rows: Vec<Any> = d
        .rows
        .into_iter()
        .map(|r| {
            let title = match r.checked {
                Some(true) => format!("☑ {}", r.title),
                Some(false) => format!("☐ {}", r.title),
                None => r.title,
            };
            let secondary = (!r.subtitle.is_empty()).then_some(r.subtitle);
            let action = r.action;
            let main = action_row(title, secondary, theme, move |s: &mut AppState| {
                if let Some(a) = action.clone() {
                    s.dispatch(a);
                }
            });
            match r.side {
                Some(t) => flex_row((
                    main.flex(1.0),
                    chip_button(t.label, t.active, theme, act(t.action)),
                ))
                .gap(Length::px(6.0))
                .boxed(),
                None => main.boxed(),
            }
        })
        .collect();
    let grid: Vec<Any> = d
        .grid
        .into_iter()
        .map(|t| tile(state, t.image.as_deref(), t.label, 90.0, t.action, theme))
        .collect();
    let grid = (!grid.is_empty()).then(|| flex_row(grid).gap(Length::px(5.0)));
    let footer = d.footer.map(|f| {
        let action = f.action;
        chip_button(f.title, false, theme, move |s: &mut AppState| {
            if let Some(a) = action.clone() {
                s.dispatch(a);
            }
        })
    });
    let members = d.members.map(|(heading, members)| {
        flex_col((
            label(heading)
                .text_size(theme.typography.small)
                .color(theme.palette.accent_text),
            flex_col(
                members
                    .into_iter()
                    .map(|m| {
                        let role = m.role.map(|r| format!(" · {r}")).unwrap_or_default();
                        flex_row((
                            avatar_sized(m.initials, avatar_color(m.user_id), 34.0, theme),
                            flex_col((
                                label(format!("{}{role}", m.name))
                                    .text_size(theme.typography.small)
                                    .color(theme.palette.text_primary),
                                (!m.status.is_empty()).then(|| {
                                    label(m.status).text_size(theme.typography.small).color(
                                        if m.online {
                                            theme.palette.accent_text
                                        } else {
                                            theme.palette.text_secondary
                                        },
                                    )
                                }),
                            ))
                            .cross_axis_alignment(CrossAxisAlignment::Start)
                            .flex(1.0),
                        ))
                        .gap(Length::px(10.0))
                    })
                    .collect::<Vec<_>>(),
            )
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(6.0)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(6.0))
    });

    let subtitle = (!d.subtitle.is_empty()).then_some(d.subtitle);
    modal_shell(
        d.title,
        subtitle,
        portal(
            flex_col((
                profile,
                tabs,
                lines,
                input,
                notice,
                flex_col(rows)
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(Length::px(2.0)),
                grid,
                footer,
                members,
            ))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(8.0))
            .padding(Padding::from_vh(Length::px(4.0), Length::px(4.0))),
        ),
        theme,
        act(Action::CloseOverlay),
    )
    .boxed()
}
