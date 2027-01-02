//! The countries to choose the calling code of: a box over the window, or a list in the form.

use tgrs_app::{
    session::{
        Action, Input,
        view_model::auth::{CountryPickerVm, CountryRowVm},
    },
    theme::sign_in::Countries,
};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{
        button::dialog_button,
        label::{label, lettered},
        push_button::button,
        scrolled::scrolled,
        text_box::Look,
    },
    classes::ClassExt,
    icons::svg_icon,
    molecules::dialog::{dialog, over_window},
};
use xilem::{
    WidgetView,
    masonry::{
        kurbo::Size,
        layout::{Dim, Length},
        properties::{LineBreaking, Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{FlexExt, flex_col, flex_row, sized_box},
};

use crate::{
    screens::{Any, act, fields::text_field},
    state::AppState,
};

/// Width and height of the box.
const BOX: Size = Size::new(320.0, 594.0);

/// The list, for the form.
pub(super) fn list(country: &CountryPickerVm, state: &AppState) -> Option<Any> {
    let theme = state.theme;
    if !country.open || state.settings.theme.sign_in.countries != Countries::List {
        return None;
    }
    let row = |row: &CountryRowVm| {
        let check = || svg_icon(theme.icons.check, theme.palette.accent_text, 14.0);
        let name = label(row.name)
            .text_size(theme.typography.body)
            .color(theme.palette.text_primary);
        let code = label(format!("+{}", row.code))
            .text_size(theme.typography.small)
            .color(theme.palette.text_secondary);
        let line = flex_row((row.selected.then(check), name.flex(1.0), code))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(theme.spacing.xs))
            .width(Dim::Stretch);
        button(line, act(Action::PickAuthCountry(row.iso2)))
            .padding(Padding::from_vh(Length::px(4.0), Length::px(8.0)))
    };
    let rows: Vec<_> = country.matches.iter().map(row).collect();
    let rows = flex_col(rows)
        .cross_axis_alignment(CrossAxisAlignment::Stretch)
        .gap(Length::px(2.0));
    let (input, purpose) = (Input::AuthCountrySearch, country.search_placeholder);
    let list = flex_col((
        text_field(state, input, purpose, Look::Search),
        sized_box(scrolled(rows)).dims((Dim::Stretch, Length::px(180.0))),
    ))
    .cross_axis_alignment(CrossAxisAlignment::Stretch)
    .gap(Length::px(theme.spacing.xs))
    .width(Dim::Stretch);
    Some(list.boxed())
}

/// The box, over the window.
pub(in crate::screens) fn country_box(state: &AppState) -> Option<Any> {
    let theme = state.theme;
    if state.session.auth.is_ready() || state.settings.theme.sign_in.countries != Countries::Box {
        return None;
    }
    let country = state.session.auth_vm().country;
    let country = country.filter(|country| country.open)?;
    let (input, purpose) = (Input::AuthCountrySearch, t!("auth-country-find"));
    let field = text_field(state, input, purpose, Look::Bare);
    let glass = svg_icon(Icon::Search.path(), theme.palette.text_secondary, 20.0);
    let search = flex_row((glass, field.flex(1.0)))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(12.0))
        .padding(Padding::horizontal(Length::px(16.0)));
    let face = theme.scaled(13.0, 18.0);
    let rows = country.matches.iter().map(|row| {
        let name = lettered(row.name, face.bold()).color(theme.palette.text_primary);
        let code = lettered(format!("+{}", row.code), face)
            .color(theme.palette.text_secondary)
            .line_break_mode(LineBreaking::Clip);
        let line = flex_row((name, code.flex(1.0)))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(8.0))
            .width(Dim::Stretch);
        button(line, act(Action::PickAuthCountry(row.iso2)))
            .with_class("country")
            .height(Length::px(36.0))
            .boxed()
    });
    let close = dialog_button(t!("auth-country-close"), theme, close_countries);
    let size = Size::new(BOX.width, BOX.height.min(state.size.height));
    let title = t!("auth-country-title").to_owned();
    let card = dialog(
        title,
        search.boxed(),
        rows.collect(),
        vec![close.boxed()],
        size,
        theme,
    );
    Some(over_window(card, theme, close_countries).boxed())
}

fn close_countries(state: &mut AppState) {
    // `Escape` can have closed it already
    if state.session.auth.country_picker_open {
        state.dispatch(Action::ToggleAuthCountryPicker);
    }
}
