//! What is open where each line of it is one line (`[panels.info] rows = "plain"`), with the
//! measures of Telegram Desktop's `settings.style` and `info.style`.

use gpui::{AnyElement, Context, Div, SharedString, Window, div, prelude::*, px};
use gpui_component::scroll::ScrollableElement;
use tgrs_app::{
    session::{
        Action,
        view_model::drawer::{DrawerRow, DrawerVm, MeVm},
    },
    theme::panels::Panel,
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{
        button::{QR, icon_button, qr_button},
        label::line,
    },
    molecules::option_row::{OptionRow, Place, option_divider, option_row},
    tokens::{NightPalette as P, Size, Typeface},
};

use super::{drawer_row, face, profile_header, small_button, under_rows};
use crate::app::{TelegramApp, run};

/// Height of the head of a box.
const HEAD: f32 = 56.0;
/// The left of its title, without a button to go back and with one.
const TITLE: f32 = 24.0;
const TITLE_AFTER_BACK: f32 = 60.0;
/// Width of its buttons, and what is beside them.
const HEAD_BUTTON: f32 = 40.0;
const BACK_LEFT: f32 = 6.0;
const CLOSE_RIGHT: f32 = 8.0;
/// At the sides of a text.
const SIDES: f32 = 22.0;
/// At the sides of a line that says two things, which has space of its own.
const FOUND_SIDES: f32 = 10.0;
/// Over and under a divider.
const SKIP: f32 = 6.0;
/// Under everything.
const BOTTOM: f32 = 8.0;
/// Height of what is about the user, on top of Settings.
const COVER: f32 = 96.0;
/// Width of the user's picture, and its left and top.
const PICTURE: f32 = 72.0;
const PICTURE_AT: [f32; 2] = [22.0, 8.0];
/// The left of what is beside it, and the tops of that.
const WORDS: f32 = 112.0;
const NAME: f32 = 12.0;
const PHONE: f32 = 37.0;
const USERNAME: f32 = 58.0;
/// What is free at its right.
const COVER_RIGHT: f32 = 20.0;
/// What is at the right of the button for the QR code.
const QR_RIGHT: f32 = 15.0;

/// A button of the head, whose icon takes the press.
fn head_button(id: &'static str, icon: Icon, action: Action, cx: &Context<TelegramApp>) -> Div {
    let button = icon_button(id, icon.path(), false, cx);
    div()
        .w(px(HEAD_BUTTON))
        .flex_shrink_0()
        .flex()
        .justify_center()
        .child(button.on_click(run(action, cx)))
}

/// `part` with space at its sides.
fn padded(part: impl IntoElement) -> Div {
    div().w_full().px(px(SIDES)).pb(px(BOTTOM)).child(part)
}

impl TelegramApp {
    /// `vm` in `place`.
    pub(super) fn plain_drawer(
        &mut self,
        mut vm: DrawerVm,
        place: Div,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let panels = &self.settings.theme.panels;
        let boxed = self.session.modal_overlay(panels);
        let height = if boxed {
            HEAD
        } else {
            panels.get(Panel::Header).size
        };
        let me = vm.me.take();
        let subtitle = Some(std::mem::take(&mut vm.subtitle));
        let subtitle = subtitle.filter(|words| !words.is_empty() && me.is_none());
        let title = std::mem::take(&mut vm.title);
        let words = line(
            title.clone(),
            Typeface::scaled(16.0, 22.0).bold(),
            P::option_text(),
        );
        let subtitle =
            subtitle.map(|words| line(words, Typeface::scaled(13.0, 18.0), P::option_hint()));
        let back = vm.back.take().map(|action| {
            let space = TITLE_AFTER_BACK - HEAD_BUTTON - BACK_LEFT;
            head_button("drawer-back", Icon::Back, action, cx)
                .ml(px(BACK_LEFT))
                .mr(px(space))
        });
        let close = head_button("drawer-close", Icon::Close, Action::CloseOverlay, cx);
        let head = div()
            .w_full()
            .h(px(height))
            .flex_shrink_0()
            .flex()
            .items_center()
            .pl(px(if back.is_some() { 0.0 } else { TITLE }))
            .children(back)
            .child(div().flex_1().min_w_0().child(words).children(subtitle))
            .child(close.mr(px(CLOSE_RIGHT)));
        let body = div().id(SharedString::from(format!("drawer {title}")));
        let body = if boxed && Size::drawer_height() <= px(0.0) {
            body.flex_initial()
        } else {
            body.flex_1()
        };
        let shown = self.plain_body(me, vm, window, cx);
        let body = body.w_full().min_h_0().overflow_y_scrollbar();
        place.flex().flex_col().child(head).child(body.child(shown))
    }

    fn plain_body(
        &mut self,
        me: Option<MeVm>,
        mut vm: DrawerVm,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let mut body = div().w_full().flex().flex_col().pb(px(BOTTOM + SKIP));
        let bulk = vm.bulk.take().into_iter();
        let rows: Vec<_> = bulk.chain(std::mem::take(&mut vm.rows)).collect();
        let mut bare = me.is_none();
        body = body.children(me.map(|me| settings_cover(me, cx)));
        let header = vm.profile.take().map(|profile| profile_header(profile, cx));
        let header = header.map(IntoElement::into_any_element);
        for part in header
            .into_iter()
            .chain(self.over_rows(&mut vm, window, cx))
        {
            body = body.child(padded(part));
            bare = false;
        }
        for (i, row) in rows.into_iter().enumerate() {
            if row.divided {
                let over = if i == 0 { 0.0 } else { SKIP };
                body = body.child(option_divider().mt(px(over)).mb(px(SKIP)));
            } else if i == 0 && bare {
                body = body.pt(px(SKIP));
            }
            body = body.child(plain_row(i, row, cx));
        }
        body.children(under_rows(vm, cx).into_iter().map(padded))
    }
}

/// The user on top of Settings.
fn settings_cover(me: MeVm, cx: &Context<TelegramApp>) -> Div {
    let [x, y] = PICTURE_AT;
    let small = || Typeface::scaled(13.0, 18.0);
    let at = |words: Div, top, right| {
        let words = words.absolute().left(px(WORDS)).top(px(top));
        words.right(px(right))
    };
    let beside_qr = COVER_RIGHT + QR + COVER_RIGHT;
    let picture = face(&me.profile, PICTURE);
    let name = line(
        me.profile.name,
        Typeface::scaled(16.0, 22.0).bold(),
        P::option_text(),
    );
    let phone = line(me.phone, small(), P::text_primary());
    let username = line(me.username, small(), P::option_hint());
    let qr = me.qr.map(|action| {
        let button = qr_button("settings-qr", Icon::QrCode.path()).absolute();
        let button = button.right(px(QR_RIGHT)).top(px((COVER - QR) / 2.0));
        button.on_click(run(action, cx))
    });
    div()
        .relative()
        .w_full()
        .h(px(COVER))
        .flex_shrink_0()
        .child(picture.absolute().left(px(x)).top(px(y)))
        .child(at(name, NAME, beside_qr))
        .child(at(phone, PHONE, beside_qr))
        .child(at(username, USERNAME, COVER_RIGHT))
        .children(qr)
}

fn plain_row(at: usize, row: DrawerRow, cx: &Context<TelegramApp>) -> AnyElement {
    if !row.explained {
        let row = drawer_row(at, row, cx);
        let place = div().w_full().px(px(FOUND_SIDES));
        return place.child(row).into_any_element();
    }
    let shown = row.icon.is_some() && row.on.is_none();
    let place = if shown {
        Place::SETTING
    } else {
        Place::PLAIN_SETTING
    };
    option(("drawer-row", at), row, place, cx)
}

/// `row` as a line that says one thing.
pub(super) fn option(
    id: (&'static str, usize),
    row: DrawerRow,
    place: Place,
    cx: &Context<TelegramApp>,
) -> AnyElement {
    // The switch says what the box before it did
    let shown = row.icon.filter(|_| row.on.is_none());
    let option = OptionRow {
        icon: shown.map(Icon::path),
        label: row.title.into(),
        value: row.value.into(),
        on: row.on,
        danger: row.danger,
    };
    let mut line = option_row(id, option, place);
    if let Some(action) = row.action {
        line = line.on_click(run(action, cx));
    }
    if row.sides.is_empty() {
        return line.into_any_element();
    }
    let sides = row.sides.into_iter().enumerate();
    let sides = sides.map(|(i, tab)| small_button(("drawer-row-side", id.1 * 8 + i), tab, cx));
    let sides = div().flex().flex_wrap().gap(px(4.0)).children(sides);
    let both = div().w_full().child(line).child(padded(sides));
    both.into_any_element()
}
