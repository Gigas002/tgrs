//! Signing in on the whole window, with everything where Telegram Desktop has it: distances
//! are from the top of a step, which is in the middle of the window (`intro.style`).

use gpui::{
    AnyElement, Context, Div, FontWeight, HighlightStyle, Pixels, SharedString, StyledText, Window,
    div, prelude::*, px,
};
use tgrs_app::session::{auth::AuthStep, view_model::auth::AuthVm};
use tgrs_gpui_ui::{
    molecules::{cover, pages::Place, steps::numbered_steps},
    tokens::{Face, Lettered, NightPalette as P, Size, Typeface},
};

use super::turning::Turned;
use crate::app::TelegramApp;

#[cfg(test)]
mod tests;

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
/// Which part of a step its main button is, if it has one.
const MAIN: usize = 3;

/// The main button of a step while pages turn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Main {
    /// It turns with the rest of the page.
    Turns,
    /// It is at its place: the other page has one, too.
    Stays,
    /// That of the other page is at its place.
    Gone,
}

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

/// What is `from` a height `to` another, with something at its top; longer if it has to be.
fn band(from: f32, to: f32) -> Div {
    div()
        .w_full()
        .flex_shrink_0()
        .min_h(px(to - from))
        .flex()
        .flex_col()
}

/// `words` in as many lines as they need.
fn paragraph(words: impl Into<SharedString>, face: Face, color: gpui::Rgba) -> Div {
    div()
        .w_full()
        .face(face)
        .text_color(color)
        .child(words.into())
}

/// A [`paragraph`] of which the first `part` like that is bold.
fn partly_strong(words: &str, part: &str, face: Face, color: gpui::Rgba) -> Div {
    let bold = HighlightStyle {
        font_weight: Some(FontWeight::SEMIBOLD),
        ..HighlightStyle::default()
    };
    let part = Some(part).filter(|part| !part.is_empty());
    let at = part.and_then(|part| Some((words.find(part)?, part.len())));
    let bold = at.map(|(at, len)| (at..at + len, bold));
    let words = StyledText::new(words.to_owned()).with_highlights(bold);
    div().w_full().face(face).text_color(color).child(words)
}

impl TelegramApp {
    pub(super) fn sign_in_page(
        &mut self,
        vm: AuthVm,
        turned: Option<Turned>,
        size: gpui::Size<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (width, height) = (size.width, f32::from(size.height));
        let cover = self.cover(&vm, width);
        let (place, went, uncovered, before) = match turned {
            Some(Turned { turn, part, before }) => (
                turn.page(part),
                turn.before(part),
                turn.uncovered(part),
                before,
            ),
            None => (Place::OWN, Place::OWN, 0.0, None),
        };
        let has_main = |vm: &AuthVm| vm.welcome || vm.show_input;
        let stays = has_main(&vm) && before.as_ref().is_some_and(has_main);
        let main = if stays { Main::Stays } else { Main::Turns };
        let step = self.step(&vm, (place, main), (height, cover.is_some()), window, cx);
        let pages = div().w_full().flex().justify_center().child(step);
        let mut cover = cover;
        let before = before.map(|before| {
            let covers = self.cover(&before, width);
            let main = if stays { Main::Gone } else { Main::Turns };
            let covered = (height, covers.is_some());
            let step = self.step(&before, (went, main), covered, window, cx);
            cover = cover.take().or(covers);
            let place = div().id("auth-page-before").absolute().top_0().left_0();
            place.w_full().flex().justify_center().child(step)
        });
        let over = px(-uncovered * cover::HEIGHT);
        let cover = cover.map(|cover| cover.absolute().top(over).left_0().right_0());
        let notice = div()
            .w_full()
            .px(px(16.0))
            .pt(px(8.0))
            .pb(px(20.0))
            .text_center()
            .text_size(Size::small())
            .line_height(Size::small() * 1.25)
            .text_color(P::sign_in_text())
            .child(vm.notice);
        let back = Self::back_button(&vm, cx).map(|back| {
            let place = div().absolute().top(px(11.0)).left(px(11.0));
            place.child(back)
        });
        let [left, right] = self.corners;
        div()
            .w_full()
            .flex()
            .flex_col()
            .bg(P::surface())
            .rounded_bl(left)
            .rounded_br(right)
            .child(
                div()
                    .id("auth-page")
                    .w_full()
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .relative()
                            .w_full()
                            .children(before)
                            .child(pages)
                            .children(cover),
                    ),
            )
            .child(notice)
            .children(back)
    }

    /// The step of `vm` at the `place` it has come to, in a window `height` high.
    fn step(
        &mut self,
        vm: &AuthVm,
        (place, main): (Place, Main),
        (height, covered): (f32, bool),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (above, parts) = match vm.step {
            AuthStep::Qr => (-18.0, self.code_step(vm, cx)),
            AuthStep::Welcome | AuthStep::Connecting | AuthStep::Ready => {
                (0.0, self.start_step(vm, cx))
            }
            _ => (1.0, self.form_step(vm, window, cx)),
        };
        let parts = parts.into_iter().enumerate().map(|(at, part)| match main {
            Main::Stays if at == MAIN => part,
            Main::Gone if at == MAIN => part.invisible(),
            _ => place.of(part),
        });
        div()
            .w(px(self.settings.theme.sign_in.width()))
            .flex_shrink_0()
            .flex()
            .flex_col()
            .pt(px(top(height, covered) + above))
            .children(parts)
    }

    /// The start page, with everything in the middle.
    fn start_step(&self, vm: &AuthVm, cx: &mut Context<Self>) -> Vec<Div> {
        let font = Typeface::scaled(22.0, 30.0).bold();
        let title = paragraph(vm.title.clone(), font, P::sign_in_title());
        let font = Typeface::scaled(15.0, 24.0);
        let hint = paragraph(vm.hint.clone(), font, P::sign_in_text());
        let error = page_error(vm).map(Styled::text_center);
        vec![
            band(0.0, 136.0),
            band(136.0, 174.0).child(title.text_center()),
            band(174.0, BUTTON)
                .child(hint.text_center())
                .children(error),
            div().w_full().children(self.main_button(vm, cx)),
        ]
    }

    /// Something to type in.
    fn form_step(&mut self, vm: &AuthVm, window: &mut Window, cx: &mut Context<Self>) -> Vec<Div> {
        let title_font = Typeface::scaled(17.0, 23.0).bold();
        let title = paragraph(vm.title.clone(), title_font, P::sign_in_title());
        let font = Typeface::scaled(13.0, 20.0);
        let line = font.line_height.unwrap_or_default();
        let strong = vm.strong.unwrap_or_default();
        let hint = partly_strong(&vm.hint, strong, font.clone(), P::sign_in_text());
        let note = vm.note.clone();
        let note = note.map(|note| paragraph(note, font.clone(), P::text_primary()));
        let resend = self.resend_button(vm, cx);
        let resend = resend.map(|resend| div().flex().child(resend));
        let call = vm.call.clone();
        let call = call.map(|call| paragraph(call, font, P::sign_in_text()));
        let under: Option<(f32, AnyElement)> = match (note, resend.or(call)) {
            (Some(note), _) => Some((16.0, note.into_any_element())),
            (None, resend) => resend.map(|resend| (24.0, resend.into_any_element())),
        };
        let under = under.map(|(space, under)| {
            let place = div().w_full().pt(px(space)).pl(px(TEXT_INDENT));
            place.child(under)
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
        let told = page_error(vm).map(|told| match centered {
            true => told.text_center(),
            false => told.pl(px(TEXT_INDENT)),
        });
        let form = div().w_full().flex().flex_col().gap(px(6.0));
        let form = form.children(self.form(vm, window, cx));
        // Before the cells is the space they are shaken in
        let form = if vm.cells.is_some() {
            form.pt(px(18.0)).pl(px(5.0))
        } else {
            form
        };
        let fields = band(top, BUTTON)
            .child(form)
            .children(under)
            .child(div().flex_1())
            .children(told)
            .pb(px(BUTTON - error) - line);
        vec![
            band(1.0, 34.0).pl(px(TEXT_INDENT)).child(title),
            band(34.0, top).pl(px(TEXT_INDENT)).child(hint),
            fields,
            band(BUTTON, 368.0).children(self.main_button(vm, cx)),
            self.links(vm, cx),
        ]
    }

    /// The QR code, and what to do with it.
    fn code_step(&mut self, vm: &AuthVm, cx: &mut Context<Self>) -> Vec<Div> {
        let code = self.sign_in_code(vm);
        let plate = div().w_full().min_h(px(204.0)).flex().flex_col();
        let plate = plate.justify_center().children(code);
        let font = Typeface::scaled(20.0, 27.0).bold();
        let title = paragraph(vm.title.clone(), font, P::sign_in_title());
        let what = if vm.steps.is_empty() {
            let font = Typeface::scaled(13.0, 20.0);
            paragraph(vm.hint.clone(), font, P::sign_in_text()).text_center()
        } else {
            numbered_steps(vm.steps.iter().copied())
        };
        let error = page_error(vm).map(Styled::text_center);
        vec![
            band(-18.0, 196.0).child(plate),
            band(196.0, 232.0).child(title.text_center()),
            band(232.0, 360.0)
                .child(div().w(px(STEPS_WIDTH)).self_center().child(what))
                .child(div().flex_1())
                .children(error),
            self.links(vm, cx),
        ]
    }

    /// What else can be done, under everything.
    fn links(&self, vm: &AuthVm, cx: &mut Context<Self>) -> Div {
        let links = div().w_full().flex().flex_col().gap(px(12.0));
        links.children(self.other_buttons(vm, cx))
    }
}

fn page_error(vm: &AuthVm) -> Option<Div> {
    let error = vm.error.clone()?;
    let font = Typeface::scaled(13.0, 20.0);
    Some(paragraph(error, font, P::sign_in_error()))
}
