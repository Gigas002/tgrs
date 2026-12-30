//! The side panel. Xilem draws no popovers, so the open menu and the emoji/sticker/GIF
//! picker show here too; otherwise the open overlay's
//! [`DrawerVm`].

use tgrs_app::{
    session::{
        Action, Input,
        composer::PickerTab,
        view_model::{
            composer::PickerVm,
            drawer::{DrawerTab, DrawerVm},
            menu::MenuVm,
        },
    },
    theme::panels::Panel,
};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{
        avatar::avatar_sized,
        button::{chip, text_button},
        label::{heading_label, label, lettered, muted_label},
        tab::tab,
        text_box::text_box,
    },
    classes::ClassExt,
    focus::focus_on,
    icons::svg_icon,
    molecules::{action_row::action_row, modal_shell::modal_shell},
    pointer_area::{AreaEvent, keep_clicks, pointer_area},
    tokens::{Control, Theme},
};
use xilem::{
    Color, WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::{
            Dimensions, Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{FlexExt, ObjectFit, button, flex_col, flex_row, image, sized_box, zstack},
};

use super::Any;
use crate::state::AppState;

fn act(action: Action) -> impl Fn(&mut AppState) + Send + Sync + 'static {
    move |s: &mut AppState| s.dispatch(action.clone())
}

/// The panel's paddings and its scrollbar.
const AROUND: f64 = 40.0;
/// Between the items of [`flow`].
const GAP: f64 = 4.0;

/// `items`, each with its width, in as many rows as they need in a `wide` panel: Xilem's
/// rows don't wrap.
fn flow(items: Vec<(f64, Any)>, wide: f64) -> Any {
    let mut rows: Vec<Vec<Any>> = Vec::new();
    let mut left = 0.0;
    for (width, item) in items {
        match rows.last_mut() {
            Some(row) if left >= width => row.push(item),
            _ => {
                rows.push(vec![item]);
                left = wide - AROUND;
            }
        }
        left -= width + GAP;
    }
    let rows: Vec<_> = rows
        .into_iter()
        .map(|row| flex_row(row).gap(Length::px(GAP)))
        .collect();
    flex_col(rows)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(GAP))
        .boxed()
}

/// A chip and about how wide it is.
fn sized_chip(text: String, active: bool, theme: Theme, action: Action) -> (f64, Any) {
    let width = width(&text, Control::Chip, 14.0, theme);
    (width, chip(text, active, theme, act(action)).boxed())
}

/// A tab and about how wide it is.
fn sized_tab(text: String, active: bool, theme: Theme, action: Action) -> (f64, Any) {
    let width = width(&text, Control::Tab, 10.0, theme);
    (width, tab(text, active, theme, act(action)).boxed())
}

/// About how wide a button saying `text` is, with `padding` at its sides if the theme has no
/// other for such a `control`.
fn width(text: &str, control: Control, padding: f64, theme: Theme) -> f64 {
    let style = theme.controls.get(control);
    let side = style.padding.map_or(padding, |[x, _]| x) + style.line(&theme.palette).0;
    text.chars().count() as f64 * f64::from(theme.faces.button.size) * 0.6 + side * 2.0
}

fn chips(tabs: Vec<DrawerTab>, wide: f64, theme: Theme) -> Any {
    flow(
        tabs.into_iter()
            .map(|t| sized_chip(t.label, t.active, theme, t.action))
            .collect(),
        wide,
    )
}

/// Side of a sticker.
const STICKER: f64 = 68.0;
/// Side of a shared picture.
const PICTURE: f64 = 92.0;
/// Width of an emoji to pick.
const EMOJI: f64 = 40.0;

/// An emoji to pick.
fn glyph_button(emoji: String, action: Action) -> (f64, Any) {
    let button = button(label(emoji).text_size(20.0), act(action))
        .padding(Length::px(6.0))
        .corner_radius(Length::px(8.0));
    (EMOJI, sized_box(button).width(Length::px(EMOJI)).boxed())
}

/// A picture tile: the decoded picture, or `fallback` until it is there.
fn tile(
    s: &mut AppState,
    path: Option<&std::path::Path>,
    fallback: Any,
    size: f64,
    action: Option<Action>,
) -> Any {
    let brush = path.and_then(|p| s.image(p));
    let content: Any = match brush {
        Some(b) => sized_box(image(b).fit(ObjectFit::Cover))
            .width(Length::px(size))
            .height(Length::px(size))
            .boxed(),
        None => sized_box(fallback)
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

/// Whether a menu or the picker is open.
pub fn is_popover_open(state: &AppState) -> bool {
    state.session.menu_vm().is_some() || state.session.composer.picker.open
}

/// The side panel, when something is open.
pub fn side_panel(state: &mut AppState) -> Option<Any> {
    let theme = state.theme;
    let wide = f64::from(state.settings.theme.panels.get(Panel::Info).size);
    if let Some(menu) = state.session.menu_vm() {
        return Some(menu_panel(menu, wide, theme));
    }
    if let Some(picker) = state.session.composer_vm().picker {
        return Some(picker_panel(state, picker, wide, theme));
    }
    let drawer = state.session.drawer_vm()?;
    Some(drawer_panel(state, drawer, wide, theme))
}

/// Centered dimmed modal overlay for non-profile overlays when `[panels.info] mode = "modal"`.
pub fn modal_overlay(state: &mut AppState) -> Option<Any> {
    if !state.session.modal_overlay(&state.settings.theme.panels) {
        return None;
    }
    let theme = state.theme;
    let drawer = state.session.drawer_vm()?;
    let card = keep_clicks(
        sized_box(drawer_panel(state, drawer, 420.0, theme))
            .width(Length::px(440.0))
            .height(Length::px(540.0))
            .background_color(theme.palette.surface)
            .corner_radius(Length::px(12.0)),
    );
    let backdrop = pointer_area(
        sized_box(label(""))
            .dims(Dimensions::new(Dim::Stretch, Dim::Stretch))
            .background_color(Color::from_rgba8(0, 0, 0, 140)),
        |s: &mut AppState, event| {
            if matches!(event, AreaEvent::Press { .. }) {
                s.dispatch(Action::CloseOverlay);
            }
        },
    );
    Some(
        zstack((backdrop, card))
            .alignment(UnitPoint::CENTER)
            .boxed(),
    )
}

fn menu_panel(vm: MenuVm, wide: f64, theme: Theme) -> Any {
    let reactions = (!vm.reactions.is_empty()).then(|| {
        flow(
            vm.reactions
                .into_iter()
                .map(|(emoji, action)| glyph_button(emoji.to_owned(), action))
                .collect(),
            wide,
        )
    });
    let items: Vec<Any> = vm
        .items
        .into_iter()
        .map(|item| {
            let fg = if item.danger {
                theme.palette.danger
            } else {
                theme.palette.text_primary
            };
            let icon = item.icon.map(|ic| svg_icon(ic.svg(), fg, 16.0));
            let text = lettered(item.label, theme.faces.button).color(fg);
            let line = flex_row((icon, text))
                .main_axis_alignment(MainAxisAlignment::Start)
                .cross_axis_alignment(CrossAxisAlignment::Center)
                .gap(Length::px(8.0))
                .width(Dim::Stretch);
            button(line, act(item.action))
                .with_class("menu-item")
                .boxed()
        })
        .collect();
    modal_shell(
        t!("gui-actions").to_owned(),
        None,
        flex_col((
            reactions,
            flex_col(items)
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::px(2.0)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(8.0)),
        theme,
        Some(theme.controls.get(Control::Menu)),
        None,
        act(Action::CloseMenu),
    )
    .boxed()
}

fn picker_panel(state: &mut AppState, vm: PickerVm, wide: f64, theme: Theme) -> Any {
    let tabs = flow(
        vm.tabs
            .into_iter()
            .map(|t| {
                let action = Action::SetPickerTab(t.tab);
                sized_tab(t.label.to_owned(), t.active, theme, action)
            })
            .collect(),
        wide,
    );
    let body: Any = match vm.tab {
        PickerTab::Emoji => flow(
            vm.emojis
                .iter()
                .map(|&e| glyph_button(e.to_owned(), Action::InsertText(e.to_owned())))
                .collect(),
            wide,
        ),
        PickerTab::Gifs => flex_col((
            muted_label(vm.gif_hint.to_owned(), theme),
            flex_col(
                vm.gif_topics
                    .into_iter()
                    .map(|(topic, text)| {
                        action_row(
                            None,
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
            let sets = flow(
                vm.sets
                    .into_iter()
                    .map(|s| sized_chip(s.title, s.active, theme, Action::OpenStickerSet(s.id)))
                    .collect(),
                wide,
            );
            let stickers = vm
                .stickers
                .into_iter()
                .map(|st| {
                    let action = Action::SendSticker(st.sticker.clone());
                    let fallback = label(st.emoji).text_size(STICKER as f32 * 0.6).boxed();
                    let image = st.image.as_deref();
                    (STICKER, tile(state, image, fallback, STICKER, Some(action)))
                })
                .collect();
            flex_col((sets, flow(stickers, wide)))
                .cross_axis_alignment(CrossAxisAlignment::Stretch)
                .gap(Length::px(6.0))
                .boxed()
        }
    };
    modal_shell(
        t!("gui-picker").to_owned(),
        None,
        flex_col((tabs, body))
            .cross_axis_alignment(CrossAxisAlignment::Stretch)
            .gap(Length::px(8.0)),
        theme,
        Some(theme.controls.get(Control::Menu)),
        None,
        act(Action::TogglePicker),
    )
    .boxed()
}

fn drawer_panel(state: &mut AppState, d: DrawerVm, wide: f64, theme: Theme) -> Any {
    let profile = d.profile.map(|p| {
        flex_col((
            avatar_sized(p.initials, theme.palette.peer(p.chat_id), 72.0, theme),
            heading_label(p.name, theme),
            (!p.status.is_empty()).then(|| muted_label(p.status, theme)),
            flex_col(
                p.fields
                    .into_iter()
                    .map(|(name, value)| muted_label(format!("{name}: {value}"), theme))
                    .collect::<Vec<_>>(),
            )
            .cross_axis_alignment(CrossAxisAlignment::Start),
            chips(p.buttons, wide, theme),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0))
    });
    let tabs = (!d.tabs.is_empty()).then(|| chips(d.tabs, wide, theme));
    let mono = d.monospace_lines;
    let lines = (!d.lines.is_empty()).then(|| {
        flex_col(
            d.lines
                .into_iter()
                .map(|l| {
                    if mono {
                        lettered(l, theme.faces.code)
                            .color(theme.palette.text_secondary)
                            .boxed()
                    } else {
                        muted_label(l, theme).boxed()
                    }
                })
                .collect::<Vec<_>>(),
        )
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(if mono { 0.0 } else { 4.0 }))
    });
    let focus = state.focus_request(Input::Overlay);
    let input = d.input.map(|i| {
        let value = state.session.overlay.input().unwrap_or_default().to_owned();
        flex_col((
            focus_on(
                focus,
                text_box(value, i.placeholder, theme, |s: &mut AppState, val| {
                    s.dispatch(Action::SetOverlayInput(val));
                })
                .on_enter(|s: &mut AppState, _| s.dispatch(Action::SubmitOverlay)),
                |_: &mut AppState, _| (),
            ),
            (!i.hint.is_empty()).then(|| muted_label(i.hint.to_owned(), theme)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(4.0))
    });
    let notice = d.notice.map(|n| muted_label(n, theme));
    let rows: Vec<Any> = d
        .bulk
        .into_iter()
        .chain(d.rows)
        .map(|r| {
            let secondary = (!r.subtitle.is_empty()).then_some(r.subtitle);
            let action = r.action;
            let main = action_row(
                r.icon.map(Icon::svg),
                r.title,
                secondary,
                theme,
                move |s: &mut AppState| {
                    if let Some(a) = action.clone() {
                        s.dispatch(a);
                    }
                },
            );
            let mut sides: Vec<_> = r.sides.into_iter().collect();
            match sides.len() {
                0 => main.boxed(),
                1 => {
                    let t = sides.remove(0);
                    flex_row((
                        main.flex(1.0),
                        text_button(t.label, t.active, theme, act(t.action)),
                    ))
                    .gap(Length::px(6.0))
                    .boxed()
                }
                // Several don't fit beside the row
                _ => flex_col((main, chips(sides, wide, theme)))
                    .cross_axis_alignment(CrossAxisAlignment::Stretch)
                    .gap(Length::px(4.0))
                    .boxed(),
            }
        })
        .collect();
    let grid: Vec<_> = d
        .grid
        .into_iter()
        .map(|t| {
            let fallback = muted_label(t.label, theme).boxed();
            (
                PICTURE,
                tile(state, t.image.as_deref(), fallback, PICTURE, t.action),
            )
        })
        .collect();
    let grid = (!grid.is_empty()).then(|| flow(grid, wide));
    let footer = d.footer.map(|f| {
        let action = f.action;
        text_button(f.title, false, theme, move |s: &mut AppState| {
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
                            avatar_sized(m.initials, theme.palette.peer(m.user_id), 34.0, theme),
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
    let on_back = d
        .back
        .map(|a| Box::new(act(a)) as Box<dyn Fn(&mut AppState) + Send + Sync>);
    modal_shell(
        d.title,
        subtitle,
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
        theme,
        None,
        on_back,
        act(Action::CloseOverlay),
    )
    .boxed()
}
