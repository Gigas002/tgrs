//! The sign-in screen, drawn from the session's
//! [`AuthVm`](tgrs_app::session::view_model::auth::AuthVm).

use tgrs_app::session::{Action, Input};
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{
        button::chip_button,
        label::{heading_label, label, muted_label},
    },
    focus::focus_on,
    icons::qr_code_card,
    tokens::{Theme, font::font_family},
};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::types::{CrossAxisAlignment, MainAxisAlignment},
    },
    style::Style,
    view::{flex_col, flex_row, sized_box, text_input},
};

use crate::state::AppState;

pub fn auth_screen(state: &mut AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let vm = state.session.auth_vm();
    let qr = vm
        .qr
        .as_ref()
        .map(|(link, _)| (state.qr_tree(link), link.clone()));
    let input = state.session.auth.input.clone();
    let secondary = state.session.auth.secondary.clone();
    let focus = state.focus_request(Input::Auth);

    let card = flex_col((
        heading_label(vm.title.to_owned(), theme),
        muted_label(vm.hint.to_owned(), theme),
        vm.error.map(|err| {
            label(err)
                .text_size(theme.typography.small)
                .color(theme.palette.danger)
        }),
        qr.map(|(tree, link)| {
            flex_col((
                tree.map(|tree| {
                    flex_row((qr_code_card(tree, 240.0, t!("gui-qr-code")),))
                        .main_axis_alignment(MainAxisAlignment::Center)
                        .width(Dim::Stretch)
                }),
                muted_label(link, theme),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(theme.spacing.sm))
            .width(Dim::Stretch)
        }),
        vm.show_input.then(|| {
            focus_on(
                focus,
                text_input(input, |s: &mut AppState, val| {
                    s.dispatch(Action::SetAuthInput(val));
                })
                .font(font_family())
                .placeholder(vm.placeholder)
                .on_enter(|s: &mut AppState, _| s.dispatch(Action::SubmitAuth)),
                |_: &mut AppState, _| (),
            )
        }),
        vm.show_secondary.then(|| {
            text_input(secondary, |s: &mut AppState, val| {
                s.dispatch(Action::SetAuthSecondary(val));
            })
            .font(font_family())
            .placeholder(vm.secondary_placeholder)
            .on_enter(|s: &mut AppState, _| s.dispatch(Action::SubmitAuth))
        }),
        vm.show_input.then(|| {
            flex_row((
                chip_button(vm.submit.to_owned(), true, theme, |s: &mut AppState| {
                    s.dispatch(Action::SubmitAuth);
                }),
                vm.qr_button.map(|text| {
                    chip_button(text.to_owned(), false, theme, |s: &mut AppState| {
                        s.dispatch(Action::UseQrLogin);
                    })
                }),
            ))
            .gap(Length::px(theme.spacing.sm))
        }),
        muted_label(vm.notice.to_owned(), theme),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(theme.spacing.md))
    .padding(Length::px(24.0))
    .background_color(theme.palette.surface)
    .corner_radius(Length::px(theme.spacing.radius));

    flex_col((sized_box(card).width(Length::px(440.0)),))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
}
