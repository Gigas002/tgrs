//! What is open where each line of it is one line (`[panels.info] rows = "plain"`), with the
//! measures of Telegram Desktop's `settings.style` and `info.style`.

use rune::{El, ScrollSpec, col, el, row};
use tgrs_app::{
    session::{
        Action,
        view_model::drawer::{DrawerRow, DrawerVm, MeVm},
    },
    theme::panels::Panel,
};
use tgrs_assets::Icon;
use tgrs_rune_ui::{
    atoms::{
        button::{icon_button, pressable},
        label::{line, strong_line},
        ripple::ripple,
    },
    icons::icon,
    molecules::option_row::{OptionRow, Place, option_divider, option_row},
    tokens::{NightPalette as P, Size, Typeface},
};

use super::drawer_row;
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
/// Width of the button for the QR code, what is at its right, and its icon.
const QR: f32 = 34.0;
const QR_RIGHT: f32 = 15.0;
const QR_ICON: f32 = 24.0;

impl TelegramApp {
    /// `vm` in `place`.
    pub(super) fn plain_drawer(&self, mut vm: DrawerVm, place: El) -> El {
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
        let words = strong_line(&*title, Typeface::scaled(16.0, 22.0), P::option_text());
        let subtitle =
            subtitle.map(|words| line(words, Typeface::scaled(13.0, 18.0), P::option_hint()));
        // The icon takes the press, whatever is around it
        let button = |icon: Icon, key, action| {
            let icon = icon_button(icon.path(), false).key(key);
            el().w(HEAD_BUTTON)
                .center()
                .child(icon.on_press(run(action)))
        };
        let back = vm.back.take().map(|action| {
            let space = TITLE_AFTER_BACK - HEAD_BUTTON - BACK_LEFT;
            button(Icon::Back, "drawer-back", action)
                .ml(BACK_LEFT)
                .mr(space)
        });
        let close = button(Icon::Close, "drawer-close", Action::CloseOverlay).mr(CLOSE_RIGHT);
        let head = row()
            .w_full()
            .h(height)
            .shrink_by(0.0)
            .items_center()
            .pl(if back.is_some() { 0.0 } else { TITLE })
            .children(back)
            .child(col().grow(1.0).shrink().child(words).children(subtitle))
            .child(close);
        let body = col().key("drawer-body").w_full().min_h(0.0);
        let body = if boxed && Size::drawer_height() <= 0.0 {
            body.shrink()
        } else {
            body.grow(1.0)
        };
        let shown = self.plain_body(me, vm).key(title);
        let body = body.scroll(ScrollSpec::default()).child(shown);
        place.child(head).child(body)
    }

    fn plain_body(&self, me: Option<MeVm>, mut vm: DrawerVm) -> El {
        let padded = |part: El| col().w_full().px(SIDES).pb(BOTTOM).child(part);
        let mut body = col().w_full().shrink_by(0.0).pb(BOTTOM + SKIP);
        let rows = vm
            .bulk
            .take()
            .into_iter()
            .chain(std::mem::take(&mut vm.rows));
        let rows: Vec<_> = rows.collect();
        let mut bare = me.is_none();
        body = body.children(me.map(|me| self.settings_cover(me)));
        let header = vm
            .profile
            .take()
            .map(|profile| self.profile_header(profile));
        for part in header.into_iter().chain(self.over_rows(&mut vm)) {
            body = body.child(padded(part));
            bare = false;
        }
        for (i, drawn) in rows.into_iter().enumerate() {
            if drawn.divided {
                let over = if i == 0 { 0.0 } else { SKIP };
                let divider = option_divider().mt(over).mb(SKIP);
                body = body.child(divider.key(format!("over row{i}")));
            } else if i == 0 && bare {
                body = body.pt(SKIP);
            }
            body = body.child(plain_row(drawn).key(format!("row{i}")));
        }
        body.children(self.under_rows(vm).into_iter().map(padded))
    }

    /// The user on top of Settings.
    fn settings_cover(&self, me: MeVm) -> El {
        let [x, y] = PICTURE_AT;
        let small = Typeface::scaled(13.0, 18.0);
        let room = Size::drawer_width() - WORDS - COVER_RIGHT;
        let beside_qr = room - QR - COVER_RIGHT;
        let at = |words: El, y, width| words.absolute(WORDS, y).w(width);
        let name = strong_line(
            &*me.profile.name,
            Typeface::scaled(16.0, 22.0),
            P::option_text(),
        );
        let qr = me.qr.map(|action| {
            let button = pressable(el().size(QR, QR).radius(QR / 2.0).center())
                .key("settings-qr")
                .label("QR")
                .hover_fill(P::surface_elevated())
                .pin(None, Some((COVER - QR) / 2.0), Some(QR_RIGHT), None);
            ripple(button, P::ripple(), QR / 2.0)
                .child(icon(Icon::QrCode.path(), QR_ICON, P::option_value()))
                .on_press(run(action))
        });
        el().key("settings-cover")
            .w_full()
            .h(COVER)
            .shrink_by(0.0)
            .child(self.face(&me.profile, PICTURE).absolute(x, y))
            .child(at(name, NAME, beside_qr))
            .child(at(
                line(me.phone, small, P::text_primary()),
                PHONE,
                beside_qr,
            ))
            .child(at(
                line(me.username, small, P::option_hint()),
                USERNAME,
                room,
            ))
            .children(qr)
    }
}

fn plain_row(drawn: DrawerRow) -> El {
    if !drawn.explained {
        return col().w_full().px(FOUND_SIDES).child(drawer_row(drawn));
    }
    let shown = drawn.icon.is_some() && drawn.on.is_none();
    let place = if shown {
        Place::SETTING
    } else {
        Place::PLAIN_SETTING
    };
    option(drawn, place)
}

/// `drawn` as a line that says one thing.
pub(super) fn option(mut drawn: DrawerRow, place: Place) -> El {
    // The switch says what the box before it did
    let shown = drawn.icon.filter(|_| drawn.on.is_none());
    let option = OptionRow {
        icon: shown.map(Icon::path),
        label: &drawn.title,
        value: &drawn.value,
        on: drawn.on,
        danger: drawn.danger,
    };
    let mut line = option_row(option, place);
    if let Some(action) = drawn.action.take() {
        line = line.on_press(run(action));
    }
    if drawn.sides.is_empty() {
        return line;
    }
    let sides = super::chips(drawn.sides);
    let sides = col().w_full().px(SIDES).pb(BOTTOM).child(sides);
    col().w_full().child(line).child(sides)
}
