//! The multi-step sign-in screen, drawn from the session's
//! [`AuthVm`](tgrs_app::session::view_model::auth::AuthVm).

use tgrs_app::session::{
    Action, Input,
    view_model::auth::{AuthVm, CountryPickerVm},
};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{
        button::{svg_icon_button, text_button},
        label::{breakable, heading_label, label, muted_paragraph},
        text_box::Look,
    },
    icons::{qr_code_card, svg_icon},
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::{
            LineBreaking, Padding,
            types::{CrossAxisAlignment, MainAxisAlignment},
        },
    },
    style::Style,
    view::{FlexExt, button, flex_col, flex_row, portal, sized_box},
};

use super::{Any, fields::text_field};
use crate::state::AppState;

pub fn auth_screen(state: &mut AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let vm = state.session.auth_vm();
    let qr = vm
        .qr
        .as_ref()
        .map(|qr| (state.qr_tree(qr), qr.link().to_owned()));
    let field = main_field(state, &vm);
    let second = vm.show_secondary.then(|| {
        text_field(
            state,
            Input::AuthSecondary,
            vm.secondary_placeholder,
            Look::Field,
        )
    });

    let header = flex_row((
        vm.can_go_back.then(|| {
            svg_icon_button(Icon::Back.svg(), false, theme, |s: &mut AppState| {
                s.dispatch(Action::AuthBack);
            })
        }),
        heading_label(vm.title, theme),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Center)
    .gap(Length::px(theme.spacing.sm));

    let country_view = vm.country.map(|country| country_picker(country, state));

    let card = flex_col((
        header,
        muted_paragraph(vm.hint, theme),
        vm.error.map(|err| {
            label(err)
                .text_size(theme.typography.small)
                .color(theme.palette.danger)
                .line_break_mode(LineBreaking::WordWrap)
        }),
        vm.welcome.then(|| {
            text_button(vm.submit.to_owned(), true, theme, |s: &mut AppState| {
                s.dispatch(Action::AuthStart);
            })
        }),
        qr.map(|(tree, link)| {
            flex_col((
                tree.map(|tree| {
                    flex_row((qr_code_card(tree, 240.0, t!("gui-qr-code")),))
                        .main_axis_alignment(MainAxisAlignment::Center)
                        .width(Dim::Stretch)
                }),
                muted_paragraph(breakable(&link), theme),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(theme.spacing.sm))
            .width(Dim::Stretch)
        }),
        vm.phone_button.map(|text| {
            text_button(text.to_owned(), false, theme, |s: &mut AppState| {
                s.dispatch(Action::AuthUsePhone);
            })
        }),
        country_view,
        field,
        second,
        vm.show_input.then(|| {
            flex_row((
                text_button(vm.submit.to_owned(), true, theme, |s: &mut AppState| {
                    s.dispatch(Action::SubmitAuth);
                }),
                vm.qr_button.map(|text| {
                    text_button(text.to_owned(), false, theme, |s: &mut AppState| {
                        s.dispatch(Action::UseQrLogin);
                    })
                }),
                vm.resend_button.map(|text| {
                    text_button(text.to_owned(), false, theme, |s: &mut AppState| {
                        s.dispatch(Action::ResendCode);
                    })
                }),
            ))
            .gap(Length::px(theme.spacing.sm))
        }),
        muted_paragraph(vm.notice.to_owned(), theme),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(theme.spacing.md))
    .padding(Length::px(24.0))
    .background_color(theme.palette.surface)
    .corner_radius(Length::px(theme.spacing.radius));

    // A row settles how wide the card is before it asks how high it gets; a column would
    // measure its text for the width of the window
    let card = sized_box(card).dims((Length::px(440.0), Dim::MaxContent));
    flex_row((card,))
        .main_axis_alignment(MainAxisAlignment::Center)
        .cross_axis_alignment(CrossAxisAlignment::Center)
}

/// What the step is there to type in, if anything.
fn main_field(state: &AppState, vm: &AuthVm) -> Option<Any> {
    let reveal = state.settings.theme.forms.reveal;
    let look = if vm.secret {
        Look::Secret {
            shown: state.show_secret && reveal,
        }
    } else if vm.example {
        Look::Example
    } else {
        Look::Field
    };
    let field = vm
        .show_input
        .then(|| text_field(state, Input::Auth, vm.placeholder, look))?;
    if !vm.secret || !reveal {
        return Some(field);
    }
    let eye = if state.show_secret {
        Icon::EyeOff
    } else {
        Icon::Eye
    };
    let eye = svg_icon_button(eye.svg(), false, state.theme, |s: &mut AppState| {
        s.show_secret = !s.show_secret;
    });
    let line = flex_row((field.flex(1.0), eye))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0));
    Some(line.boxed())
}

fn country_picker(country: CountryPickerVm, state: &AppState) -> impl WidgetView<AppState> + use<> {
    let theme = state.theme;
    let list = country.open.then(|| {
        let rows: Vec<_> = country
            .matches
            .into_iter()
            .map(|row| {
                let iso2 = row.iso2;
                let check = row
                    .selected
                    .then(|| svg_icon(theme.icons.check, theme.palette.accent_text, 14.0));
                button(
                    flex_row((
                        check,
                        label(row.name.to_owned())
                            .text_size(theme.typography.body)
                            .color(theme.palette.text_primary)
                            .flex(1.0),
                        label(format!("+{}", row.code))
                            .text_size(theme.typography.small)
                            .color(theme.palette.text_secondary),
                    ))
                    .cross_axis_alignment(CrossAxisAlignment::Center)
                    .gap(Length::px(theme.spacing.xs))
                    .width(Dim::Stretch),
                    move |s: &mut AppState| s.dispatch(Action::PickAuthCountry(iso2)),
                )
                .padding(Padding::from_vh(Length::px(4.0), Length::px(8.0)))
            })
            .collect();
        flex_col((
            text_field(
                state,
                Input::AuthCountrySearch,
                country.search_placeholder,
                Look::Search,
            ),
            sized_box(
                portal(
                    flex_col(rows)
                        .cross_axis_alignment(CrossAxisAlignment::Stretch)
                        .gap(Length::px(2.0)),
                )
                .constrain_horizontal(true),
            )
            .dims((Dim::Stretch, Length::px(180.0))),
        ))
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(theme.spacing.xs))
        .width(Dim::Stretch)
    });

    flex_col((
        text_button(country.selected_label, false, theme, |s: &mut AppState| {
            s.dispatch(Action::ToggleAuthCountryPicker)
        }),
        country.formatted_phone.map(|formatted| {
            label(formatted)
                .text_size(theme.typography.small)
                .color(theme.palette.accent_text)
        }),
        list,
    ))
    .cross_axis_alignment(CrossAxisAlignment::Start)
    .gap(Length::px(theme.spacing.xs))
    .width(Dim::Stretch)
}

#[cfg(test)]
mod tests;
