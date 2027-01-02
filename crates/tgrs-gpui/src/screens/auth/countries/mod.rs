//! The countries to choose the calling code of: a box over the window, or a list in the form.

use gpui::{AnyElement, Context, Div, Pixels, Role, Window, deferred, div, prelude::*, px};
use gpui_component::scroll::ScrollableElement;
use tgrs_app::{
    session::{Action, Input, view_model::auth::CountryPickerVm},
    theme::sign_in::Countries,
};
use tgrs_assets::Icon;
use tgrs_gpui_ui::{
    atoms::{button::icon, ripple::ripple, text_box::Look},
    molecules::dialog::{dialog, dialog_button, over_window},
    tokens::{Lettered, NightPalette, Size, Typeface},
};
use tgrs_i18n::t;

use crate::app::TelegramApp;

/// Width and height of the box.
const BOX: (f32, f32) = (320.0, 594.0);

impl TelegramApp {
    /// The list, for the form.
    pub(super) fn country_list(
        &mut self,
        country: &CountryPickerVm,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        if !country.open || self.settings.theme.sign_in.countries != Countries::List {
            return Vec::new();
        }
        let (input, purpose) = (Input::AuthCountrySearch, country.search_placeholder);
        let search = self.text_box(input, purpose, Look::Search, window, cx);
        let rows = country.matches.iter().enumerate().map(|(idx, row)| {
            let iso2 = row.iso2;
            let chosen = row
                .selected
                .then(|| icon(Icon::Check.path(), 14.0, NightPalette::accent_text()));
            let name = div()
                .text_size(Size::body())
                .text_color(NightPalette::text_primary())
                .child(row.name);
            div()
                .id(("auth-country", idx))
                .flex()
                .items_center()
                .justify_between()
                .px(px(10.))
                .py(px(6.))
                .rounded(Size::radius())
                .cursor_pointer()
                .hover(|s| s.bg(NightPalette::surface_hover()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dispatch(Action::PickAuthCountry(iso2), cx);
                }))
                .children(ripple(NightPalette::ripple(), Size::radius()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(6.))
                        .children(chosen)
                        .child(name),
                )
                .child(
                    div()
                        .text_size(Size::small())
                        .text_color(NightPalette::text_secondary())
                        .child(format!("+{}", row.code)),
                )
        });
        let list = div()
            .id("auth-country-list")
            .max_h(px(200.))
            .overflow_y_scrollbar()
            .flex()
            .flex_col()
            .gap(px(2.))
            .children(rows);
        let search = search.map(IntoElement::into_any_element);
        search
            .into_iter()
            .chain([list.into_any_element()])
            .collect()
    }

    /// The box, over a window `height` high.
    pub(crate) fn country_box(
        &mut self,
        height: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.session.auth.is_ready() || self.settings.theme.sign_in.countries != Countries::Box {
            return None;
        }
        let country = self.session.auth_vm().country;
        let country = country.filter(|country| country.open)?;
        let (input, purpose) = (Input::AuthCountrySearch, t!("auth-country-find"));
        let field = self.text_box(input, purpose, Look::Bare, window, cx);
        let glass = icon(Icon::Search.path(), 20.0, NightPalette::text_secondary());
        let search = div()
            .w_full()
            .flex()
            .items_center()
            .px(px(16.0))
            .gap(px(12.0))
            .child(glass)
            .children(field.map(|field| field.flex_1().min_w_0()));
        let rows = country.matches.iter().map(|row| {
            let iso2 = row.iso2;
            let font = Typeface::scaled(13.0, 18.0);
            let name = div().flex_shrink_0().face(font.clone().bold());
            let code = div().min_w_0().truncate().face(font);
            div()
                .id(iso2)
                .role(Role::Button)
                .aria_label(row.name)
                .w_full()
                .h(px(36.0))
                .flex_shrink_0()
                .flex()
                .items_center()
                .px(px(22.0))
                .gap(px(8.0))
                .cursor_pointer()
                .hover(|row| row.bg(NightPalette::surface_elevated()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.dispatch(Action::PickAuthCountry(iso2), cx);
                }))
                .children(ripple(NightPalette::ripple(), px(0.0)))
                .child(
                    name.text_color(NightPalette::text_primary())
                        .child(row.name),
                )
                .child(
                    code.text_color(NightPalette::text_secondary())
                        .child(format!("+{}", row.code)),
                )
                .into_any_element()
        });
        let rows: Vec<AnyElement> = rows.collect();
        let close = dialog_button("auth-country-close", t!("auth-country-close"), cx);
        let close = close.on_click(cx.listener(|this, _, _, cx| this.close_countries(cx)));
        let title = t!("auth-country-title");
        let card: Div = dialog(title, Some(search.into_any_element()), rows, [close])
            .w(px(BOX.0))
            .h(px(BOX.1).min(height))
            .on_mouse_down_out(cx.listener(|this, _, _, cx| this.close_countries(cx)));
        let layer = over_window("auth-country-layer", card);
        Some(deferred(layer).priority(2).into_any_element())
    }

    fn close_countries(&mut self, cx: &mut Context<Self>) {
        // `Escape` can have closed it already
        if self.session.auth.country_picker_open {
            self.dispatch(Action::ToggleAuthCountryPicker, cx);
        }
    }
}
