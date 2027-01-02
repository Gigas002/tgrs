//! Signing in on the whole window, with everything where Telegram Desktop has it: distances
//! are from the top of a step, which is in the middle of the window (`intro.style`).

use rune::{Align, El, ScrollSpec, col, row};
use tgrs_app::{
    session::{auth::AuthStep, view_model::auth::AuthVm},
    theme::motion::Pages,
};
use tgrs_rune_ui::{
    atoms::label::{paragraph, partly_strong, strong, strong_paragraph},
    molecules::{
        cover,
        pages::{covering, staying, turning},
        steps::numbered_steps,
    },
    tokens::{NightPalette as P, Size, Typeface},
};

use crate::app::TelegramApp;

/// Height of a step.
const STEP: f32 = 406.0;
/// The least space over a step.
const MIN_TOP: f32 = 76.0;
/// Where the main button is.
const BUTTON: f32 = 266.0;
/// How much further to the right than the fields the texts over them begin.
const TEXT_INDENT: f32 = 4.0;
/// Width of what tells what to do with a QR code.
const STEPS_WIDTH: f32 = 292.0;

/// Where a step begins in a window `height` high; further down where it is `covered` and
/// there is space.
fn top(height: f32, covered: bool) -> f32 {
    /// How much further down at most, and how high a window has to be for any and all of it.
    const MORE: f32 = 30.0;
    const FROM: f32 = 480.0;
    const FULL: f32 = 590.0;

    let top = ((height - STEP) / 2.0).max(MIN_TOP);
    if !covered {
        return top;
    }
    let left = (top + BUTTON + MORE - FROM) / (FULL - FROM);
    top + ((1.0 - left.clamp(0.0, 1.0)) * MORE).round()
}

/// What is `from` a height `to` another, with `content` at its top; longer if it has to be.
fn band(from: f32, to: f32, content: impl IntoIterator<Item = El>) -> El {
    col().w_full().min_h(to - from).children(content)
}

impl TelegramApp {
    pub(super) fn sign_in_page(&self, vm: AuthVm, cover: Option<El>, height: f32) -> El {
        let (above, step) = match vm.step {
            AuthStep::Qr => (-18.0, self.code_step(&vm)),
            AuthStep::Welcome | AuthStep::Connecting | AuthStep::Ready => {
                (0.0, self.start_step(&vm))
            }
            _ => (1.0, self.form_step(&vm)),
        };
        let step = col()
            .key(vm.title.clone())
            .w(self.settings.theme.sign_in.width())
            .shrink_by(0.0)
            .self_center()
            .pt(top(height, cover.is_some()) + above)
            .children(step);
        let slides = self.settings.theme.motion.pages == Pages::Slide;
        let pages = col().w_full();
        let pages = if slides {
            turning(pages, step, self.turn)
        } else {
            pages.child(step)
        };
        let cover = cover.map(|cover| {
            let cover = cover.pin(Some(0.0), Some(0.0), Some(0.0), None);
            if slides {
                covering(cover.key("cover"), cover::HEIGHT)
            } else {
                cover
            }
        });
        let notice = paragraph(vm.notice, Size::small(), P::sign_in_text()).align(Align::Center);
        let back = Self::back_button(&vm);
        col()
            .w_full()
            .h_full()
            .fill(P::surface())
            .child(
                col()
                    .w_full()
                    .grow(1.0)
                    .min_h(0.0)
                    .scroll(ScrollSpec::default())
                    .child(col().w_full().child(pages).children(cover)),
            )
            .child(col().w_full().px(16.0).pt(8.0).pb(20.0).child(notice))
            .children(back.map(|back| back.pin(Some(11.0), Some(11.0), None, None)))
    }

    /// The start page, with everything in the middle.
    fn start_step(&self, vm: &AuthVm) -> Vec<El> {
        let title = strong_paragraph(
            vm.title.clone(),
            Typeface::scaled(22.0, 30.0),
            P::sign_in_title(),
        );
        let hint = paragraph(
            vm.hint.clone(),
            Typeface::scaled(15.0, 24.0),
            P::sign_in_text(),
        );
        let error = self.page_error(vm).map(|error| error.align(Align::Center));
        vec![
            band(0.0, 136.0, []),
            band(136.0, 174.0, [title.align(Align::Center)]),
            band(174.0, BUTTON, [hint.align(Align::Center)]).children(error),
            col().w_full().children(self.page_button(vm)),
        ]
    }

    /// Something to type in.
    fn form_step(&self, vm: &AuthVm) -> Vec<El> {
        let title = strong_paragraph(
            vm.title.clone(),
            Typeface::scaled(17.0, 23.0),
            P::sign_in_title(),
        );
        let font = Typeface::scaled(13.0, 20.0);
        let hint = partly_strong(&vm.hint, vm.strong.unwrap_or(""), font, P::sign_in_text());
        let note = vm.note.clone();
        let note = note.map(|note| (16.0, paragraph(note, font, P::text_primary())));
        let resend = self.resend_button(vm);
        let call = vm.call.clone();
        let call = call.map(|call| paragraph(call, font, P::sign_in_text()));
        let resend = resend.or(call).map(|resend| (24.0, resend));
        let under = note.or(resend).map(|(space, under)| {
            let under = row().w_full().pt(space).pl(TEXT_INDENT).child(under);
            under.key("under-field")
        });
        let top = if vm.step == AuthStep::Password {
            74.0
        } else {
            96.0
        };
        // Its own place, in one line; more than that goes up from there
        let error = match vm.step {
            AuthStep::Code | AuthStep::EmailCode | AuthStep::Password => 220.0,
            _ => 235.0,
        };
        let centered = vm.step == AuthStep::Registration;
        let told = self.page_error(vm).map(|told| match centered {
            true => told.align(Align::Center),
            false => row().w_full().pl(TEXT_INDENT).child(told),
        });
        let form = col().w_full().gap(6.0).children(self.form(vm));
        // Before the cells is the space they are shaken in
        let form = if vm.cells.is_some() {
            form.pt(18.0).pl(5.0)
        } else {
            form
        };
        let fields = band(top, BUTTON, [form])
            .children(under)
            .child(row().grow(1.0))
            .children(told)
            .pb(BUTTON - error - font.line_height);
        let main = self.page_button(vm);
        vec![
            band(1.0, 34.0, [title]).pl(TEXT_INDENT),
            band(34.0, top, [hint]).pl(TEXT_INDENT),
            fields,
            band(BUTTON, 368.0, main),
            col().w_full().gap(12.0).children(self.other_buttons(vm)),
        ]
    }

    /// The QR code, and what to do with it.
    fn code_step(&self, vm: &AuthVm) -> Vec<El> {
        let code = self.sign_in_code(vm);
        let plate = col().w_full().min_h(204.0).justify_center().children(code);
        let title = strong(
            vm.title.clone(),
            Typeface::scaled(20.0, 27.0),
            P::sign_in_title(),
        );
        let what = if vm.steps.is_empty() {
            let hint = paragraph(
                vm.hint.clone(),
                Typeface::scaled(13.0, 20.0),
                P::sign_in_text(),
            );
            hint.align(Align::Center)
        } else {
            numbered_steps(vm.steps.iter().copied())
        };
        let error = self.page_error(vm).map(|error| error.align(Align::Center));
        vec![
            band(-18.0, 196.0, [plate, row().h(10.0)]),
            band(196.0, 232.0, [title.self_center()]),
            band(
                232.0,
                360.0,
                [col().w(STEPS_WIDTH).self_center().child(what)],
            )
            .child(row().grow(1.0))
            .children(error),
            col().w_full().gap(12.0).children(self.other_buttons(vm)),
        ]
    }

    /// The main button, which stays where it is from one page to the next.
    fn page_button(&self, vm: &AuthVm) -> Option<El> {
        let button = self.main_button(vm)?;
        Some(match self.settings.theme.motion.pages {
            Pages::Fade => button,
            Pages::Slide => staying(button, "auth-main"),
        })
    }

    fn page_error(&self, vm: &AuthVm) -> Option<El> {
        let error = vm.error.clone()?;
        let font = Typeface::scaled(13.0, 20.0);
        Some(paragraph(error, font, P::sign_in_error()))
    }
}
