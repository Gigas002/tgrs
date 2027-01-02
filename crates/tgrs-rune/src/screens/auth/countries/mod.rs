//! The countries to choose the calling code of: a box over the window, or a list in the form.

use rune::{El, ScrollSpec, col, row};
use tgrs_app::{
    session::{Action, Input, view_model::auth::CountryPickerVm},
    theme::sign_in::Countries,
};
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_rune_ui::{
    atoms::{
        button::pressable,
        label::{line, strong},
        ripple::ripple,
        text_box::Look,
    },
    icons::icon,
    molecules::{
        dialog::{dialog, dialog_button, over_window},
        row::two_line_row,
    },
    tokens::{NightPalette as P, Typeface},
};

use crate::app::{TelegramApp, run};

/// Maximum height of the list in a form.
const MAX_HEIGHT: f32 = 200.0;
/// Width and height of the box.
const BOX: (f32, f32) = (320.0, 594.0);

impl TelegramApp {
    /// The list, for the form.
    pub(super) fn country_list(&self, country: &CountryPickerVm) -> Vec<El> {
        if !country.open || self.settings.theme.sign_in.countries != Countries::List {
            return Vec::new();
        }
        let search = self.text_box(
            Input::AuthCountrySearch,
            country.search_placeholder,
            Look::Search,
        );
        let rows = country.matches.iter().map(|c| {
            let subtitle = format!("+{}", c.code);
            let icon_path = c.selected.then(|| Icon::Check.path());
            two_line_row(icon_path, c.name, &subtitle, true)
                .key(c.iso2)
                .on_press(run(Action::PickAuthCountry(c.iso2)))
        });
        let list = col()
            .max_h(MAX_HEIGHT)
            .scroll(ScrollSpec::default())
            .children(rows);
        vec![search, list]
    }

    /// The box, over a window `height` high.
    pub(crate) fn country_box(&self, height: f32) -> Option<El> {
        if self.session.auth.is_ready() || self.settings.theme.sign_in.countries != Countries::Box {
            return None;
        }
        let country = self
            .session
            .auth_vm()
            .country
            .filter(|country| country.open)?;
        let field = self.text_box(
            Input::AuthCountrySearch,
            t!("auth-country-find"),
            Look::Bare,
        );
        let glass = icon(Icon::Search.path(), 20.0, P::text_secondary());
        let search = row().w_full().items_center().px(16.0).gap(12.0);
        let rows = country.matches.iter().map(|c| {
            let font = Typeface::scaled(13.0, 18.0);
            let country = pressable(row().w_full().h(36.0).shrink_by(0.0))
                .items_center()
                .px(22.0)
                .gap(8.0)
                .hover_fill(P::surface_elevated())
                .a11y_selected(c.selected);
            ripple(country, P::ripple(), 0.0)
                .child(strong(c.name, font, P::text_primary()))
                .child(line(format!("+{}", c.code), font, P::text_secondary()).shrink())
                .key(c.iso2)
                .on_press(run(Action::PickAuthCountry(c.iso2)))
        });
        let close = dialog_button(t!("auth-country-close"))
            .key("country-close")
            .on_press(run(Action::ToggleAuthCountryPicker));
        let card = dialog(
            t!("auth-country-title"),
            Some(search.child(glass).child(field)),
            rows,
            [close],
        );
        let card =
            card.key("country-box")
                .w(BOX.0)
                .h(BOX.1.min(height))
                .modal(true, |app: &mut Self| {
                    // `Escape` can have closed it already
                    if app.session.auth.country_picker_open {
                        app.dispatch(Action::ToggleAuthCountryPicker);
                    }
                });
        Some(over_window(card).key("country-layer"))
    }
}
