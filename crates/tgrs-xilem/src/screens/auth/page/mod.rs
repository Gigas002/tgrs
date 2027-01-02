//! Signing in on the whole window, with everything where Telegram Desktop has it: distances
//! are from the top of a step, which is in the middle of the window (`intro.style`).

use tgrs_app::session::{auth::AuthStep, view_model::auth::AuthVm};
use tgrs_xilem_ui::{
    atoms::{
        label::{label, paragraph},
        message_text::partly_strong,
        scrolled::scrolled,
    },
    molecules::{
        pages::{Part, turning},
        steps::numbered_steps,
    },
    tokens::Theme,
};
use xilem::{
    AnyWidgetView, TextAlign, WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::{
            Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{FlexExt, FlexSpacer, ZStackExt, flex_col, flex_row, sized_box, zstack},
};

use super::{Any, padded};
use crate::state::AppState;

#[cfg(test)]
mod tests;

/// Height of a step.
const STEP: f64 = 406.0;
/// The least space over a step.
const MIN_TOP: f64 = 76.0;
/// Where the main button is.
const BUTTON: f64 = 266.0;
/// How much further to the right than the fields the texts over them begin.
const TEXT_INDENT: f64 = 4.0;
/// Width of what tells what to do with a QR code.
const STEPS_WIDTH: f64 = 292.0;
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
fn top(height: f64, covered: bool) -> f64 {
    /// How much further down at most, and how high a window has to be for any and all of it.
    const MORE: f64 = 30.0;
    const FROM: f64 = 480.0;
    const FULL: f64 = 590.0;

    let top = ((height - STEP) / 2.0).max(MIN_TOP);
    if !covered {
        return top;
    }
    let left = (top + BUTTON + MORE - FROM) / (FULL - FROM);
    top + ((1.0 - left.clamp(0.0, 1.0)) * MORE).round()
}

/// `parts` from top to bottom, all as wide as there is space.
fn column(parts: Vec<Any>) -> impl WidgetView<AppState> {
    flex_col(parts)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .width(Dim::Stretch)
}

/// What is `from` a height `to` another: some `parts` at its top, and one at its `bottom`;
/// longer if it has to be.
fn band(from: f64, to: f64, parts: Vec<Any>, bottom: Option<Any>) -> Any {
    let least = sized_box(label("")).dims((Length::ZERO, Length::px(to - from)));
    let inside = flex_col((column(parts), FlexSpacer::Flex(1.0), bottom))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO);
    flex_row((least, inside.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .boxed()
}

/// `child` is a `part` of the page that there is or was, as far as that has turned unless it
/// `stays`.
fn turned(state: &AppState, child: Any, part: Part, stays: bool) -> Any {
    let now = state.turned.now.filter(|_| !stays);
    let behind = state.theme.palette.surface;
    let over = |state: &mut AppState, times| state.turned.end(times);
    turning(child, part, now, behind, over).boxed()
}

/// The step of `vm` at the top of the window; its main button if it has one is as `main` says.
fn step(state: &mut AppState, vm: &AuthVm, covered: bool, (part, main): (Part, Main)) -> Any {
    let (above, step) = match vm.step {
        AuthStep::Qr => (-18.0, code_step(state, vm)),
        AuthStep::Welcome | AuthStep::Connecting | AuthStep::Ready => (0.0, start_step(state, vm)),
        _ => (1.0, form_step(state, vm)),
    };
    let step = step.into_iter().enumerate();
    let step = step.filter(|(at, _)| main != Main::Gone || *at != MAIN);
    let step = step.map(|(at, view)| {
        let stays = main == Main::Stays && at == MAIN;
        turned(state, view, part, stays)
    });
    let step = column(step.collect());
    let width = f64::from(state.settings.theme.sign_in.width());
    let over = top(state.size.height, covered) + above;
    let step = padded(step, [over, 0.0, 0.0]);
    let step = sized_box(step).dims((Length::px(width), Dim::MaxContent));
    flex_row((step,))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .width(Dim::Stretch)
        .boxed()
}

pub(super) fn page(state: &mut AppState, vm: AuthVm) -> Any {
    let theme = state.theme;
    let before = state.turned.before.clone();
    let has_main = |vm: &AuthVm| vm.welcome || vm.show_input;
    let stays = has_main(&vm) && before.as_ref().is_some_and(has_main);
    let [main, other_main] = if stays {
        [Main::Stays, Main::Gone]
    } else {
        [Main::Turns; 2]
    };
    let cover = super::start_cover(state, &vm);
    let now = step(state, &vm, cover.is_some(), (Part::Comes, main));
    let (before, other_cover) = before.map_or((None, None), |before| {
        let cover = super::start_cover(state, &before);
        let step = step(state, &before, cover.is_some(), (Part::Goes, other_main));
        (Some(step), cover)
    });
    let cover = cover.or(other_cover);
    let cover = cover.map(|cover| {
        let cover = sized_box(turned(state, cover, Part::Cover, false));
        cover.width(Dim::Stretch).alignment(UnitPoint::TOP)
    });
    let before = before.map(|before| before.alignment(UnitPoint::TOP));
    let step = zstack((before, now.alignment(UnitPoint::TOP), cover));
    let small = theme.typography.small;
    let face = theme.scaled(13.0, 13.0).sized(small).in_lines(small * 1.25);
    let color = theme.palette.sign_in_text;
    let notice = paragraph(vm.notice, face, color, TextAlign::Center);
    let notice = sized_box(notice).padding(Padding {
        top: Length::px(8.0),
        bottom: Length::px(20.0),
        ..Padding::horizontal(Length::px(16.0))
    });
    let whole = flex_col((scrolled(step).flex(1.0), notice))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .background_color(theme.palette.surface);
    let back = super::back_button(state, &vm).map(|back| {
        let place = padded(back, [11.0, 11.0, 0.0]);
        place.alignment(UnitPoint::TOP_LEFT)
    });
    zstack((whole, back)).boxed()
}

/// The start page, with everything in the middle.
fn start_step(state: &AppState, vm: &AuthVm) -> Vec<Any> {
    let (theme, middle) = (state.theme, TextAlign::Center);
    let face = theme.scaled(22.0, 30.0).bold();
    let title = paragraph(&vm.title, face, theme.palette.sign_in_title, middle);
    let face = theme.scaled(15.0, 24.0);
    let hint = paragraph(&vm.hint, face, theme.palette.sign_in_text, middle);
    let mut told = vec![hint.boxed()];
    told.extend(page_error(vm, theme, middle));
    let mut parts = vec![
        band(0.0, 136.0, Vec::new(), None),
        band(136.0, 174.0, vec![title.boxed()], None),
        band(174.0, BUTTON, told, None),
    ];
    parts.extend(super::main_button(state, vm));
    parts
}

/// Something to type in.
fn form_step(state: &AppState, vm: &AuthVm) -> Vec<Any> {
    let (theme, start) = (state.theme, TextAlign::Start);
    let palette = theme.palette;
    let face = theme.scaled(17.0, 23.0).bold();
    let title = paragraph(&vm.title, face, palette.sign_in_title, start);
    let face = theme.scaled(13.0, 20.0);
    let line = f64::from(face.line.unwrap_or_default());
    let strong = vm.strong.unwrap_or_default();
    let hint = partly_strong(&vm.hint, strong, (face, palette.sign_in_text), theme);
    let note = vm.note.as_ref();
    let note = note.map(|note| paragraph(note, face, palette.text_primary, start).boxed());
    // In a row it is only as wide as its words
    let resend = super::resend_button(state, vm);
    let resend = resend.map(|resend| flex_row((resend,)).width(Dim::Stretch).boxed());
    let call = vm.call.as_ref();
    let call = call.map(|call| paragraph(call, face, palette.sign_in_text, start).boxed());
    let under = match (note, resend.or(call)) {
        (Some(note), _) => Some((16.0, note)),
        (None, resend) => resend.map(|resend| (24.0, resend)),
    };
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
    let under_it = BUTTON - error - line;
    let told = if vm.step == AuthStep::Registration {
        let told = page_error(vm, theme, TextAlign::Center);
        told.map(|told| padded(told, [0.0, 0.0, under_it]))
    } else {
        let told = page_error(vm, theme, start);
        told.map(|told| padded(told, [0.0, TEXT_INDENT, under_it]))
    };
    let form = flex_col(super::form(state, vm))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(6.0))
        .width(Dim::Stretch);
    // Before the cells is the space they are shaken in
    let form = if vm.cells.is_some() {
        padded(form, [18.0, 5.0, 0.0])
    } else {
        form.boxed()
    };
    let mut fields = vec![form];
    fields.extend(under.map(|(space, under)| padded(under, [space, TEXT_INDENT, 0.0])));
    let indented = |text: Any| vec![padded(text, [0.0, TEXT_INDENT, 0.0])];
    let main = super::main_button(state, vm);
    vec![
        band(1.0, 34.0, indented(title.boxed()), None),
        band(34.0, top, indented(hint.boxed()), None),
        band(top, BUTTON, fields, told),
        band(BUTTON, 368.0, main.into_iter().collect(), None),
        links(state, vm),
    ]
}

/// The QR code, and what to do with it.
fn code_step(state: &mut AppState, vm: &AuthVm) -> Vec<Any> {
    let code = super::sign_in_code(state, vm);
    let theme = state.theme;
    let (palette, middle) = (theme.palette, TextAlign::Center);
    let plate = zstack((code,)).dims((Dim::Stretch, Length::px(204.0)));
    let face = theme.scaled(20.0, 27.0).bold();
    let title = paragraph(&vm.title, face, palette.sign_in_title, middle);
    let what = if vm.steps.is_empty() {
        let face = theme.scaled(13.0, 20.0);
        paragraph(&vm.hint, face, palette.sign_in_text, middle).boxed()
    } else {
        numbered_steps(&vm.steps, theme).boxed()
    };
    let what = flex_row((sized_box(what).width(Length::px(STEPS_WIDTH)),))
        .main_axis_alignment(MainAxisAlignment::Center)
        .width(Dim::Stretch);
    vec![
        band(-18.0, 196.0, vec![plate.boxed()], None),
        band(196.0, 232.0, vec![title.boxed()], None),
        band(
            232.0,
            360.0,
            vec![what.boxed()],
            page_error(vm, theme, middle),
        ),
        links(state, vm),
    ]
}

/// What else can be done, under everything.
fn links(state: &AppState, vm: &AuthVm) -> Any {
    flex_col(super::other_buttons(state, vm))
        .gap(Length::px(12.0))
        .width(Dim::Stretch)
        .boxed()
}

fn page_error(vm: &AuthVm, theme: Theme, align: TextAlign) -> Option<Box<AnyWidgetView<AppState>>> {
    let color = theme.palette.sign_in_error;
    let error = vm.error.as_ref()?;
    Some(paragraph(error, theme.scaled(13.0, 20.0), color, align).boxed())
}
