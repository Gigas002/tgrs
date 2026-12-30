//! Signing in on a card in the middle of the window.

use tgrs_app::session::view_model::auth::AuthVm;
use tgrs_xilem_ui::{
    atoms::label::{breakable, label, muted_paragraph},
    molecules::steps::numbered_steps,
};
use xilem::{
    FontWeight, WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{
            LineBreaking,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{FlexExt, flex_col, flex_row, sized_box},
};

use super::Any;
use crate::state::AppState;

/// The card's width, if the theme has no other.
const WIDTH: f64 = 440.0;

/// `part` in the middle of a line.
fn centered(part: Any) -> Any {
    flex_row((part,))
        .main_axis_alignment(MainAxisAlignment::Center)
        .width(Dim::Stretch)
        .boxed()
}

pub(super) fn card(state: &mut AppState, vm: AuthVm, cover: Option<Any>) -> Any {
    let theme = state.theme;
    let palette = theme.palette;
    let gap = Length::px(theme.spacing.sm);
    let style = state.settings.theme.sign_in;
    let code = super::sign_in_code(state, &vm).map(|code| {
        let link = vm.qr.as_ref().map(|qr| breakable(qr.link()));
        flex_col((
            centered(code),
            link.map(|link| muted_paragraph(link, theme)),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(gap)
        .width(Dim::Stretch)
        .boxed()
    });
    let state = &*state;
    let title = label(vm.title.clone())
        .text_size(theme.typography.heading)
        .weight(FontWeight::SEMI_BOLD)
        .color(palette.sign_in_title)
        .line_break_mode(LineBreaking::Clip);
    let header = flex_row((super::back_button(state, &vm), title))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(gap);
    let text = |text: String, color| {
        label(text)
            .text_size(theme.typography.small)
            .color(color)
            .line_break_mode(LineBreaking::WordWrap)
            .boxed()
    };
    let what = if vm.steps.is_empty() {
        text(vm.hint.clone(), palette.sign_in_text)
    } else {
        numbered_steps(&vm.steps, theme).boxed()
    };
    let error = vm.error.clone();
    let error = error.map(|error| text(error, palette.sign_in_error));
    let mut parts = vec![header.boxed(), what];
    parts.extend(error);
    parts.extend(code);
    parts.extend(super::form(state, &vm));
    let main = super::main_button(state, &vm);
    let mut others = super::other_buttons(state, &vm);
    others.extend(super::resend_button(state, &vm));
    if style.wide_buttons {
        parts.extend(main);
        parts.extend(others.into_iter().map(centered));
    } else if vm.show_input {
        let buttons = main.into_iter().chain(others).collect::<Vec<_>>();
        parts.push(flex_row(buttons).gap(gap).boxed());
    } else {
        parts.extend(main.into_iter().chain(others));
    }
    parts.push(muted_paragraph(vm.notice.to_owned(), theme).boxed());
    let card = flex_col(parts)
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(theme.spacing.md))
        .padding(Length::px(24.0))
        .background_color(palette.surface)
        .corner_radius(Length::px(theme.spacing.radius));
    // A row settles how wide the card is before it asks how high it gets; a column would
    // measure its text for the width of the window
    let width = style.width.map_or(WIDTH, f64::from);
    let card = sized_box(card).dims((Length::px(width), Dim::MaxContent));
    let middle = flex_row((card,))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center);
    flex_col((cover, middle.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::ZERO)
        .boxed()
}
