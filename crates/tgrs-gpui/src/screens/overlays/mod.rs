//! The right-hand drawer: whatever overlay is open, drawn from the session's generic
//! [`DrawerVm`].

use gpui::{
    AnyElement, BoxShadow, Context, Div, MouseButton, ObjectFit, Pixels, SharedString, Stateful,
    Window, deferred, div, img, point, prelude::*, px,
};
use gpui_component::{button::Button, scroll::ScrollableElement};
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
use tgrs_gpui_ui::{
    atoms::{
        avatar::{Avatar, Face, avatar, dot},
        button::{ButtonKind, chip, icon_button, text_button},
        frame::frame,
        label::titles,
        text_box::Look,
    },
    molecules::row::two_line_row,
    tokens::{NightPalette, Size, faded},
};

use crate::app::{TelegramApp, run};

mod plain;
mod profile;

#[cfg(test)]
mod tests;

/// How high a box over the window is.
#[derive(Debug, PartialEq)]
enum Height {
    /// So high.
    Always(Pixels),
    /// As high as what is in it, up to this.
    AtMost(Pixels),
}

/// The height of a box where the theme has `wanted`, with `top` over it in a window that is
/// `window` high. The pages of a session, once it is `ready`, keep their height while they
/// change.
fn height(wanted: Pixels, top: Pixels, window: Pixels, ready: bool) -> Height {
    if wanted <= px(0.) {
        Height::AtMost(window - 2. * top.max(px(20.)))
    } else if ready {
        Height::Always(wanted)
    } else {
        Height::AtMost(wanted)
    }
}

fn secondary(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(Size::small())
        .text_color(NightPalette::text_secondary())
        .child(text.into())
}

/// The picture of a profile, `size` wide.
pub(super) fn face(p: &ProfileHeaderVm, size: f32) -> Div {
    let face = Avatar {
        face: Face::of(p.avatar.clone(), p.initials.clone()),
        colors: NightPalette::picture(color_seed(p.chat_id)),
        dot: None,
    };
    avatar(face, size)
}

/// A member of a group, as a picture.
fn member_face(member: &MemberVm) -> Avatar {
    Avatar {
        face: Face::Text(member.initials.clone().into()),
        colors: NightPalette::picture(member.user_id),
        dot: dot(member.online),
    }
}

fn small_button(id: (&'static str, usize), tab: DrawerTab, cx: &Context<TelegramApp>) -> Button {
    chip(id, tab.label, tab.active, cx).on_click(run(tab.action, cx))
}

fn drawer_row(idx: usize, row: DrawerRow, cx: &Context<TelegramApp>) -> AnyElement {
    let sides: Vec<_> = row
        .sides
        .into_iter()
        .enumerate()
        .map(|(i, tab)| small_button(("drawer-row-side", idx * 8 + i), tab, cx))
        .collect();
    let icon = row.icon.map(Icon::path);
    let main = two_line_row(
        ("drawer-row", idx),
        icon,
        row.title,
        row.subtitle,
        row.action.is_some(),
    );
    let main = match row.action {
        Some(action) => main.on_click(run(action, cx)),
        None => main,
    };
    match sides.len() {
        0 => main.into_any_element(),
        1 => div()
            .flex()
            .items_center()
            .gap(px(6.))
            .child(div().flex_1().min_w_0().child(main))
            .children(sides)
            .into_any_element(),
        // Several don't fit beside the row
        _ => div()
            .flex()
            .flex_col()
            .child(main)
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .px(px(10.))
                    .pb(px(6.))
                    .children(sides),
            )
            .into_any_element(),
    }
}

fn profile_header(p: ProfileHeaderVm, cx: &Context<TelegramApp>) -> Div {
    let face = face(&p, 72.0);
    let buttons = p.buttons.into_iter().enumerate();
    let buttons = buttons.map(|(i, tab)| small_button(("profile-btn", i), tab, cx));
    div()
        .flex()
        .flex_col()
        .items_center()
        .gap(px(4.))
        .pb(px(8.))
        .child(face)
        .child(
            div()
                .text_size(Size::heading())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(NightPalette::text_primary())
                .child(p.name),
        )
        .when(!p.status.is_empty(), |d| d.child(secondary(p.status)))
        .children(p.fields.into_iter().map(|(label, value)| {
            div().w_full().child(secondary(label)).child(
                div()
                    .text_size(Size::small())
                    .text_color(NightPalette::text_primary())
                    .child(value),
            )
        }))
        .child(
            div()
                .pt(px(6.))
                .flex()
                .flex_wrap()
                .justify_center()
                .gap(px(6.))
                .children(buttons),
        )
}

fn tile(i: usize, tile: DrawerTile, cx: &Context<TelegramApp>) -> Stateful<Div> {
    let shown = div()
        .id(("sm-tile", i))
        .size(px(90.))
        .rounded(px(6.))
        .overflow_hidden()
        .bg(NightPalette::surface_elevated())
        .border_1()
        .border_color(NightPalette::border())
        .hover(|s| s.border_color(NightPalette::accent()))
        .cursor_pointer()
        .flex()
        .items_center()
        .justify_center();
    let shown = match tile.action {
        Some(action) => shown.on_click(run(action, cx)),
        None => shown,
    };
    match tile.image {
        Some(path) => shown.child(img(path).size(px(90.)).object_fit(ObjectFit::Cover)),
        None => shown.child(secondary(tile.label)),
    }
}

fn members(heading: String, members: &[MemberVm]) -> Div {
    let person = |m: &MemberVm| {
        let color = if m.online {
            NightPalette::accent_text()
        } else {
            NightPalette::text_secondary()
        };
        let name = div()
            .overflow_hidden()
            .whitespace_nowrap()
            .text_size(Size::small())
            .font_weight(gpui::FontWeight::SEMIBOLD)
            .text_color(NightPalette::text_primary())
            .child(m.name.clone());
        let status = Some(m.status.clone()).filter(|status| !status.is_empty());
        let words = div().flex_1().min_w_0().flex().flex_col().child(name);
        let role = m.role.clone();
        div()
            .py(px(4.))
            .flex()
            .items_center()
            .gap(px(10.))
            .child(avatar(member_face(m), 34.0))
            .child(words.children(status.map(|words| secondary(words).text_color(color))))
            .children(role.map(|role| secondary(role).text_color(NightPalette::accent_text())))
    };
    div()
        .mt(px(12.))
        .pt(px(10.))
        .border_t_1()
        .border_color(NightPalette::border())
        .flex()
        .flex_col()
        .gap(px(6.))
        .child(
            div()
                .text_size(Size::small())
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .text_color(NightPalette::accent_text())
                .child(heading),
        )
        .children(members.iter().map(person))
}

/// What is under the rows.
fn under_rows(vm: DrawerVm, cx: &Context<TelegramApp>) -> Vec<AnyElement> {
    let mut parts = Vec::new();
    if !vm.grid.is_empty() {
        let tiles = vm.grid.into_iter().enumerate();
        let tiles = tiles.map(|(i, shown)| tile(i, shown, cx));
        let grid = div().pt(px(8.)).flex().flex_wrap().gap(px(5.));
        parts.push(grid.children(tiles).into_any_element());
    }
    if let Some(footer) = vm.footer {
        let button = text_button("drawer-footer", footer.title, ButtonKind::Quiet, cx);
        let button = button.mt(px(8.)).w_full();
        let button = match footer.action {
            Some(action) => button.on_click(run(action, cx)),
            None => button,
        };
        parts.push(button.into_any_element());
    }
    if let Some((heading, shown)) = vm.members {
        parts.push(members(heading, &shown).into_any_element());
    }
    parts
}

impl TelegramApp {
    /// What is over the rows; it is taken from `vm`.
    fn over_rows(
        &mut self,
        vm: &mut DrawerVm,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let mut parts = Vec::new();
        if !vm.tabs.is_empty() {
            let tabs = std::mem::take(&mut vm.tabs).into_iter().enumerate();
            let tabs = tabs.map(|(i, tab)| small_button(("drawer-tab", i), tab, cx));
            let tabs = div().flex().flex_wrap().gap(px(4.)).children(tabs);
            parts.push(tabs.into_any_element());
        }
        if let Some(qr) = vm.qr.take() {
            let code = self.qr_code(Some(&qr)).py(px(8.));
            parts.push(code.into_any_element());
        }
        if !vm.lines.is_empty() {
            let lines = std::mem::take(&mut vm.lines).into_iter().map(secondary);
            let lines = div().flex().flex_col().gap(px(4.)).children(lines);
            parts.push(lines.into_any_element());
        }
        if let Some(input) = vm.input.take() {
            let typed = self.text_box(Input::Overlay, input.placeholder, Look::Field, window, cx);
            parts.extend(typed.map(IntoElement::into_any_element));
            if !input.hint.is_empty() {
                parts.push(secondary(input.hint).into_any_element());
            }
        }
        if let Some(notice) = vm.notice.take() {
            let notice = div().py(px(18.)).child(secondary(notice));
            parts.push(notice.into_any_element());
        }
        parts
    }

    /// What is open beside the chat, in `place`.
    pub(crate) fn render_overlay_drawer(
        &mut self,
        place: Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        if let Some(profile) = self.session.profile_page_vm() {
            return Some(profile::page(profile, place, cx));
        }
        let vm = self.session.drawer_vm()?;
        Some(match self.settings.theme.panels.info_rows {
            InfoRows::Plain => self.plain_drawer(vm, place, window, cx),
            InfoRows::Explained => self.explained_drawer(vm, place, window, cx),
        })
    }

    /// `vm` in `place`, where what a line does is under it.
    fn explained_drawer(
        &mut self,
        mut vm: DrawerVm,
        place: Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let title = std::mem::take(&mut vm.title);
        let subtitle = std::mem::take(&mut vm.subtitle);
        let back = vm.back.take().map(|action| {
            let back = icon_button("drawer-back", Icon::Back.path(), false, cx);
            back.on_click(run(action, cx))
        });
        let close = icon_button("drawer-close", Icon::Close.path(), false, cx);
        let words = titles(title.clone(), subtitle, NightPalette::text_secondary());
        let head = div()
            .h(px(self.settings.theme.panels.get(Panel::Header).size))
            .flex_shrink_0()
            .px(px(14.))
            .border_b_1()
            .border_color(NightPalette::border())
            .flex()
            .items_center()
            .gap(px(6.))
            .children(back)
            .child(words)
            .child(close.on_click(run(Action::CloseOverlay, cx)));

        let mut body = div().flex().flex_col().gap(Size::xs());
        body = body.children(vm.profile.take().map(|p| profile_header(p, cx)));
        body = body.children(self.over_rows(&mut vm, window, cx));
        let rows = vm.bulk.take().into_iter();
        let rows = rows.chain(std::mem::take(&mut vm.rows)).enumerate();
        body = body.children(rows.map(|(i, row)| drawer_row(i, row, cx)));
        body = body.children(under_rows(vm, cx));

        // Before somebody is signed in, a box is only as high as what is in it
        let scroll = div().id(SharedString::from(format!("drawer {title}")));
        let scroll = if self.session.auth.is_ready() {
            scroll.flex_1()
        } else {
            scroll.flex_initial()
        };
        let scroll = scroll.min_h_0().overflow_y_scrollbar();
        let scroll = scroll.p(Size::md()).child(body);
        place.flex().flex_col().child(head).child(scroll)
    }

    /// Renders the active non-profile overlay in a centered dimmed modal layer when
    /// `[panels.info] mode = "modal"`.
    pub(crate) fn render_modal_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.session.modal_overlay(&self.settings.theme.panels) {
            return None;
        }
        let shadow = BoxShadow {
            color: faded(NightPalette::bg(), 0.6).into(),
            offset: point(px(0.), px(4.)),
            blur_radius: px(24.),
            spread_radius: px(0.),
            inset: false,
        };
        let top = Size::drawer_top();
        let card = div()
            .relative()
            .w(Size::drawer_width())
            .rounded(Size::drawer_radius())
            .bg(NightPalette::surface())
            .shadow(vec![shadow])
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation());
        let ready = self.session.auth.is_ready();
        let window_height = window.viewport_size().height;
        let card = match height(Size::drawer_height(), top, window_height, ready) {
            Height::Always(height) => card.h(height),
            Height::AtMost(height) => card.max_h(height),
        };
        let line = frame(Size::drawer_radius(), NightPalette::drawer_border());
        let card = self.render_overlay_drawer(card, window, cx)?.child(line);
        let layer = div()
            .id("modal-layer")
            .absolute()
            .inset_0()
            .bg(NightPalette::dim())
            .flex()
            .flex_col()
            .items_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, cx| this.dispatch(Action::CloseOverlay, cx)),
            )
            .child(card);
        let layer = if top > px(0.) {
            layer.pt(top)
        } else {
            layer.justify_center()
        };
        Some(deferred(layer).priority(2).into_any_element())
    }
}
