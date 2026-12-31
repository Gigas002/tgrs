//! What is open beside the chat or over the window: the emoji, stickers and GIFs, or the open
//! overlay's [`DrawerVm`].

use std::path::Path;

use tgrs_app::{
    session::{
        Action, Input,
        view_model::{
            color_seed,
            drawer::{DrawerRow, DrawerTab, DrawerTile, DrawerVm, MemberVm, ProfileHeaderVm},
        },
    },
    theme::panels::{InfoRows, Panel},
};
use tgrs_assets::Icon;
use tgrs_xilem_ui::{
    arrange::{Item, Place, rows},
    atoms::{
        avatar::{Avatar, Face, avatar, dot},
        button::{chip, text_button},
        divider::h_divider,
        label::{heading_label, lettered, muted_paragraph},
        line::line,
        text_box::Look,
    },
    molecules::{
        action_row::{ActionRow, action_row},
        modal_box::{Height, modal_box},
        modal_shell::{Head, modal_shell},
    },
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{
            Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{FlexExt, ObjectFit, button, flex_col, flex_row, image, sized_box},
};

use super::{Any, act, fields::text_field, qr};
use crate::state::AppState;

mod picker;
mod plain;
mod profile;

#[cfg(test)]
mod tests;

/// Side of a shared picture.
const PICTURE: f64 = 90.0;

/// `views` beside each other, `gap` apart, in as many rows as they need.
fn flow(gap: f64, views: impl IntoIterator<Item = Any>) -> Any {
    let items = views.into_iter().map(|view| Item::new(Place::Start, view));
    rows(gap, items.collect()).boxed()
}

/// `views` under each other, `gap` apart.
fn list(gap: f64, views: Vec<Any>) -> Any {
    flex_col(views)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(gap))
        .boxed()
}

fn small_button(tab: DrawerTab, theme: Theme) -> Any {
    chip(tab.label, tab.active, theme, act(tab.action)).boxed()
}

/// A tile of a picture, or of `fallback` until that is there.
fn tile(
    state: &mut AppState,
    path: Option<&Path>,
    fallback: Any,
    size: f64,
    action: Option<Action>,
) -> Any {
    let picture = path.and_then(|path| state.image(path));
    let shown = match picture {
        Some(picture) => image(picture).fit(ObjectFit::Cover).boxed(),
        None => fallback,
    };
    let shown = sized_box(shown).dims((Length::px(size), Length::px(size)));
    match action {
        Some(action) => button(shown, act(action))
            .padding(Length::ZERO)
            .corner_radius(Length::px(6.0))
            .boxed(),
        None => shown.boxed(),
    }
}

/// The picture of a profile, `size` wide.
pub(super) fn face(state: &mut AppState, p: &ProfileHeaderVm, size: f64, theme: Theme) -> Any {
    let photo = p.avatar.as_deref().and_then(|path| state.photo(path));
    let face = Avatar {
        face: Face::of(photo, p.initials.clone()),
        colors: theme.palette.picture(color_seed(p.chat_id)),
        dot: None,
    };
    avatar(face, size, theme).boxed()
}

/// A member of a group, as a picture.
fn member_face(member: &MemberVm, theme: Theme) -> Avatar {
    Avatar {
        face: Face::Text(member.initials.clone()),
        colors: theme.palette.picture(member.user_id),
        dot: dot(member.online, theme),
    }
}

/// What is open beside the chat.
pub fn side_panel(state: &mut AppState) -> Option<Any> {
    let theme = state.theme;
    if let Some(vm) = state.session.composer_vm().picker {
        return Some(picker::picker(state, vm, theme));
    }
    let shown = sized_box(drawer(state, theme)?);
    Some(shown.background_color(theme.palette.surface).boxed())
}

/// The height of a box where the theme has `wanted`, with `top` over it in a window that is
/// `window` high. The pages of a session, once it is `ready`, keep their height while they
/// change.
fn height(wanted: f64, top: f64, window: f64, ready: bool) -> Height {
    if wanted <= 0.0 {
        Height::AtMost(window - 2.0 * top.max(20.0))
    } else if ready {
        Height::Always(wanted)
    } else {
        Height::AtMost(wanted)
    }
}

/// What is open over the window, where the theme has it there.
pub fn modal_overlay(state: &mut AppState) -> Option<Any> {
    if !state.session.modal_overlay(&state.settings.theme.panels) {
        return None;
    }
    let theme = state.theme;
    let (sizes, ready) = (theme.spacing, state.session.auth.is_ready());
    let window = state.size.height;
    let high = height(sizes.drawer_height, sizes.drawer_top, window, ready);
    let inside = drawer(state, theme)?;
    Some(modal_box(inside, high, theme, act(Action::CloseOverlay)).boxed())
}

fn drawer_row(row: DrawerRow, theme: Theme) -> Any {
    let shown = ActionRow {
        icon: row.icon.map(Icon::path),
        title: row.title,
        subtitle: row.subtitle,
    };
    let main = action_row(shown, theme, row.action.map(act));
    let mut sides = row.sides;
    match sides.len() {
        0 => main,
        1 => {
            let side = small_button(sides.remove(0), theme);
            flex_row((main.flex(1.0), side))
                .gap(Length::px(6.0))
                .boxed()
        }
        // Several don't fit beside the row
        _ => {
            let sides = sides.into_iter().map(|side| small_button(side, theme));
            let sides = sized_box(flow(6.0, sides)).padding(Padding {
                bottom: Length::px(6.0),
                ..Padding::horizontal(Length::px(10.0))
            });
            list(0.0, vec![main, sides.boxed()])
        }
    }
}

fn profile_header(state: &mut AppState, p: ProfileHeaderVm, theme: Theme) -> Any {
    let face = face(state, &p, 72.0, theme);
    let status = Some(p.status).filter(|status| !status.is_empty());
    let fields = p.fields.into_iter().map(|(name, value)| {
        let value =
            lettered(value, theme.text(theme.typography.small)).color(theme.palette.text_primary);
        let both = flex_col((muted_paragraph(name.to_owned(), theme), value))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::ZERO);
        both.boxed()
    });
    let buttons = p.buttons.into_iter().map(|tab| small_button(tab, theme));
    let buttons = sized_box(flow(4.0, buttons)).width(Dim::Stretch);
    flex_col((
        face,
        heading_label(p.name, theme),
        status.map(|status| muted_paragraph(status, theme)),
        sized_box(list(4.0, fields.collect())).width(Dim::Stretch),
        buttons,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(4.0))
    .padding(Padding::bottom(Length::px(8.0)))
    .boxed()
}

fn grid(state: &mut AppState, tiles: Vec<DrawerTile>, theme: Theme) -> Any {
    let tiles = tiles.into_iter().map(|shown| {
        let fallback = muted_paragraph(shown.label, theme).boxed();
        tile(
            state,
            shown.image.as_deref(),
            fallback,
            PICTURE,
            shown.action,
        )
    });
    let tiles = flow(5.0, tiles.collect::<Vec<_>>());
    sized_box(tiles)
        .padding(Padding::top(Length::px(8.0)))
        .boxed()
}

fn members(heading: String, members: &[MemberVm], theme: Theme) -> Any {
    let palette = theme.palette;
    let small = theme.text(theme.typography.small);
    let person = |member: &MemberVm| {
        let color = if member.online {
            palette.accent_text
        } else {
            palette.text_secondary
        };
        let name = line(&member.name, small.bold(), palette.text_primary);
        let status = Some(&member.status).filter(|status| !status.is_empty());
        let status = status.map(|status| line(status, small, color));
        let words = flex_col((name, status))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::ZERO);
        let role = member.role.as_deref();
        flex_row((
            avatar(member_face(member, theme), 34.0, theme),
            words.flex(1.0),
            role.map(|role| line(role, small, palette.accent_text)),
        ))
        .gap(Length::px(10.0))
        .padding(Padding::vertical(Length::px(4.0)))
        .boxed()
    };
    let heading = line(&heading, small.bold(), palette.accent_text).boxed();
    let mut shown = vec![h_divider(theme).boxed(), heading];
    shown.extend(members.iter().map(person));
    sized_box(list(6.0, shown))
        .padding(Padding::top(Length::px(12.0)))
        .boxed()
}

/// What is over the rows; it is taken from `vm`.
fn over_rows(state: &mut AppState, vm: &mut DrawerVm, theme: Theme) -> Vec<Any> {
    let mut parts = Vec::new();
    if !vm.tabs.is_empty() {
        let tabs = std::mem::take(&mut vm.tabs).into_iter();
        parts.push(flow(4.0, tabs.map(|tab| small_button(tab, theme))));
    }
    if let Some(code) = vm.qr.take() {
        let code = flex_row((qr::code(state, Some(&code)),))
            .main_axis_alignment(MainAxisAlignment::Center)
            .width(Dim::Stretch);
        let code = sized_box(code).padding(Padding::vertical(Length::px(8.0)));
        parts.push(code.boxed());
    }
    if !vm.lines.is_empty() {
        let lines = std::mem::take(&mut vm.lines).into_iter();
        let lines = lines.map(|words| muted_paragraph(words, theme).boxed());
        parts.push(list(4.0, lines.collect()));
    }
    if let Some(input) = vm.input.take() {
        let typed = text_field(state, Input::Overlay, input.placeholder, Look::Field);
        parts.push(typed.boxed());
        if !input.hint.is_empty() {
            parts.push(muted_paragraph(input.hint.to_owned(), theme).boxed());
        }
    }
    if let Some(notice) = vm.notice.take() {
        let notice = sized_box(muted_paragraph(notice, theme));
        parts.push(notice.padding(Padding::vertical(Length::px(18.0))).boxed());
    }
    parts
}

/// What is under the rows.
fn under_rows(state: &mut AppState, vm: DrawerVm, theme: Theme) -> Vec<Any> {
    let mut parts = Vec::new();
    if !vm.grid.is_empty() {
        parts.push(grid(state, vm.grid, theme));
    }
    if let Some(footer) = vm.footer {
        let action = footer.action;
        let more = text_button(footer.title, false, theme, move |state: &mut AppState| {
            if let Some(action) = action.clone() {
                state.dispatch(action);
            }
        });
        let more = sized_box(more).width(Dim::Stretch);
        parts.push(more.padding(Padding::top(Length::px(8.0))).boxed());
    }
    if let Some((heading, shown)) = vm.members {
        parts.push(members(heading, &shown, theme));
    }
    parts
}

/// What is open, as the theme says.
fn drawer(state: &mut AppState, theme: Theme) -> Option<Any> {
    if let Some(profile) = state.session.profile_page_vm() {
        return Some(profile::page(state, profile, theme));
    }
    let vm = state.session.drawer_vm()?;
    Some(match state.settings.theme.panels.info_rows {
        InfoRows::Plain => plain::plain_drawer(state, vm, theme),
        InfoRows::Explained => explained_drawer(state, vm, theme),
    })
}

/// `vm`, where what a line does is under it.
fn explained_drawer(state: &mut AppState, mut vm: DrawerVm, theme: Theme) -> Any {
    let head = Head {
        title: std::mem::take(&mut vm.title),
        subtitle: std::mem::take(&mut vm.subtitle),
        height: f64::from(state.settings.theme.panels.get(Panel::Header).size),
        on_back: vm.back.take().map(|action| Box::new(act(action)) as _),
    };
    let mut parts = Vec::new();
    if let Some(profile) = vm.profile.take() {
        parts.push(profile_header(state, profile, theme));
    }
    parts.extend(over_rows(state, &mut vm, theme));
    let bulk = vm.bulk.take().into_iter();
    let shown = bulk.chain(std::mem::take(&mut vm.rows));
    parts.extend(shown.map(|row| drawer_row(row, theme)));
    parts.extend(under_rows(state, vm, theme));
    let body = list(theme.spacing.xs, parts);
    modal_shell(head, body, theme, None, act(Action::CloseOverlay)).boxed()
}
