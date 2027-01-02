//! The screens to sign in with (start page, QR code, phone number with countries, codes,
//! password, registration), drawn from the session's [`AuthVm`]. The theme's `[sign_in]` says
//! where the parts are and which they are; here are those that every layout has.

mod card;
mod cells;
pub(super) mod countries;
mod page;

use tgrs_app::{
    session::{
        Action, Input, Open,
        overlay::SettingsPage,
        view_model::auth::{AuthVm, CountryPickerVm},
    },
    theme::sign_in::Layout,
};
use tgrs_assets::Icon;
use tgrs_client::ConnectionState;
use tgrs_i18n::t;
use tgrs_xilem_ui::{
    atoms::{
        button::{dialog_button, link, svg_icon_button, text_button, wide_button},
        label::label,
        spinner::waiting,
        text_box::{Look, select},
    },
    icons::svg_icon,
    molecules::cover::cover,
    pointer_area::{AreaEvent, pointer_area},
};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length, UnitPoint},
        properties::{Padding, types::CrossAxisAlignment},
    },
    style::Style,
    view::{FlexExt, ZStackExt, flex_col, flex_row, sized_box, zstack},
};

use super::{Any, act, fields::text_field, qr};
use crate::state::AppState;

/// What is shown until somebody is signed in.
pub fn auth_screen(state: &mut AppState) -> impl WidgetView<AppState> + use<> {
    let vm = state.session.auth_vm();
    let settings = settings_button(state, &vm);
    let settings = settings.map(|button| button.alignment(UnitPoint::TOP_RIGHT));
    let corner = connection_corner(state);
    let corner = corner.map(|corner| corner.alignment(UnitPoint::BOTTOM_LEFT));
    let screen = match state.settings.theme.sign_in.layout {
        Layout::Card => {
            let cover = start_cover(state, &vm);
            card::card(state, vm, cover)
        }
        Layout::Page => page::page(state, vm),
    };
    zstack((screen, settings, corner))
}

/// The button at the top right for what can be set without an account.
fn settings_button(state: &AppState, vm: &AuthVm) -> Option<Any> {
    /// From the edges of the window.
    const SPACE: f64 = 10.0;

    let is_first = vm.welcome || vm.connecting;
    (state.settings.theme.sign_in.settings && !is_first).then(|| {
        let open = act(Action::Open(Open::Settings(SettingsPage::SignedOut)));
        let button = dialog_button(&t!("drawer-settings").to_uppercase(), state.theme, open);
        let button = sized_box(button).padding(Length::px(SPACE));
        button.boxed()
    })
}

/// The top of the start page.
fn start_cover(state: &AppState, vm: &AuthVm) -> Option<Any> {
    /// Width of the mark.
    const MARK: f64 = 104.0;
    /// What the client is for: people and chats at the left, what they have at the right.
    const ICONS: [[Icon; 4]; 2] = [
        [
            Icon::FolderGroups,
            Icon::Emoji,
            Icon::FolderChannels,
            Icon::Attach,
        ],
        [Icon::Bell, Icon::Lock, Icon::Star, Icon::Topics],
    ];
    let style = &state.settings.theme.sign_in;
    // Whoever only waits for the connection there is signed in
    let starts = vm.welcome || (vm.connecting && !style.start_at_once);
    (starts && style.cover).then(|| {
        let theme = state.theme;
        let own = || svg_icon(Icon::Mark.path(), theme.palette.accent_fg, MARK).boxed();
        let mark = qr::logo(state, MARK).unwrap_or_else(own);
        let icons = ICONS.map(|side| side.map(Icon::path));
        cover(state.size.width, mark, icons, theme).boxed()
    })
}

/// That there is no connection, in the corner, as Telegram Desktop has it: only waiting for a
/// network is told in words, unless they point at it.
fn connection_corner(state: &AppState) -> Option<Any> {
    /// From the edges of the window.
    const SPACE: f64 = 7.0;

    if !state.settings.theme.sign_in.start_at_once {
        return None;
    }
    let text = state.session.connection_banner()?;
    let waits = state.session.connection_state == ConnectionState::WaitingForNetwork;
    let told = (waits || state.connection_pointed).then_some(text);
    let disc = waiting(told, state.theme);
    let disc = pointer_area(disc, |state: &mut AppState, event| {
        if let AreaEvent::Hover(over) = event {
            state.connection_pointed = over;
        }
    });
    let place = sized_box(disc.with_hover()).padding(Length::px(SPACE));
    Some(place.boxed())
}

/// The code to sign in with, or the plate that waits for it.
fn sign_in_code(state: &mut AppState, vm: &AuthVm) -> Option<Any> {
    (vm.qr.is_some() || vm.qr_waits).then(|| qr::code(state, vm.qr.as_ref()))
}

/// To the step before.
fn back_button(state: &AppState, vm: &AuthVm) -> Option<Any> {
    vm.can_go_back.then(|| {
        let back = act(Action::AuthBack);
        svg_icon_button(Icon::Back.path(), false, state.theme, back).boxed()
    })
}

/// The button for what the step is there for.
fn main_button(state: &AppState, vm: &AuthVm) -> Option<Any> {
    let action = if vm.welcome {
        Action::AuthStart
    } else if vm.show_input {
        Action::SubmitAuth
    } else {
        return None;
    };
    Some(if state.settings.theme.sign_in.wide_buttons {
        wide_button(vm.submit, state.theme, act(action)).boxed()
    } else {
        text_button(vm.submit.to_owned(), true, state.theme, act(action)).boxed()
    })
}

/// What else can be done.
fn other_buttons(state: &AppState, vm: &AuthVm) -> Vec<Any> {
    let button = |label: Option<&str>, action| Some(other_button(state, label?, action));
    let phone = button(vm.phone_button, Action::AuthUsePhone);
    let qr = button(vm.qr_button, Action::UseQrLogin);
    [phone, qr].into_iter().flatten().collect()
}

/// The button to get a code another way.
fn resend_button(state: &AppState, vm: &AuthVm) -> Option<Any> {
    Some(other_button(state, vm.resend_button?, Action::ResendCode))
}

/// A button that isn't the main one, which is a link in some themes.
fn other_button(state: &AppState, label: &str, action: Action) -> Any {
    if state.settings.theme.sign_in.wide_buttons {
        link(label, state.theme, act(action)).boxed()
    } else {
        text_button(label.to_owned(), false, state.theme, act(action)).boxed()
    }
}

/// Everything to type in or to choose from.
fn form(state: &AppState, vm: &AuthVm) -> Vec<Any> {
    let mut form = Vec::new();
    if let Some(country) = &vm.country {
        form.push(country_picker(country, state));
    }
    if let Some(name) = vm.country.as_ref().and_then(|country| country.calling_code) {
        /// Width of the calling code, and of the space after it.
        const CODE: (f64, f64) = (64.0, 11.0);
        let code = text_field(state, Input::AuthCallingCode, name, Look::Short);
        let number = text_field(state, Input::Auth, vm.placeholder, Look::AfterShort);
        let line = flex_row((code.width(Length::px(CODE.0)), number.flex(1.0)))
            .cross_axis_alignment(CrossAxisAlignment::Start)
            .gap(Length::px(CODE.1))
            .width(Dim::Stretch);
        form.push(line.boxed());
    } else if let Some(vm_cells) = &vm.cells {
        form.push(cells::code_cells(state, vm_cells, &vm.title));
    } else if vm.show_input {
        form.push(main_field(state, vm));
    }
    if vm.show_secondary {
        let purpose = vm.secondary_placeholder;
        let field = text_field(state, Input::AuthSecondary, purpose, Look::Field);
        form.push(field);
    }
    form
}

/// What the step is there to type in.
fn main_field(state: &AppState, vm: &AuthVm) -> Any {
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
    let field = text_field(state, Input::Auth, vm.placeholder, look);
    if !vm.secret || !reveal {
        return field;
    }
    let eye = if state.show_secret {
        Icon::EyeOff
    } else {
        Icon::Eye
    };
    let eye = svg_icon_button(eye.path(), false, state.theme, |s: &mut AppState| {
        s.show_secret = !s.show_secret;
    });
    flex_row((field.flex(1.0), eye))
        .cross_axis_alignment(CrossAxisAlignment::Center)
        .gap(Length::px(4.0))
        .boxed()
}

/// The country that was chosen, which opens the others.
fn country_picker(country: &CountryPickerVm, state: &AppState) -> Any {
    let theme = state.theme;
    let chosen = country.selected_label.clone();
    let toggle = act(Action::ToggleAuthCountryPicker);
    let button = if country.calling_code.is_some() {
        select(chosen, Icon::Expand.path(), theme, toggle)
    } else {
        text_button(chosen, false, theme, toggle).boxed()
    };
    let formatted = country.formatted_phone.clone().map(|formatted| {
        label(formatted)
            .text_size(theme.typography.small)
            .color(theme.palette.accent_text)
    });
    flex_col((button, formatted, countries::list(country, state)))
        .cross_axis_alignment(CrossAxisAlignment::Start)
        .gap(Length::px(theme.spacing.xs))
        .width(Dim::Stretch)
        .boxed()
}

/// `inside` with that much space over, left of and under it.
fn padded(inside: impl WidgetView<AppState>, [top, left, bottom]: [f64; 3]) -> Any {
    let space = Padding {
        top: Length::px(top),
        left: Length::px(left),
        bottom: Length::px(bottom),
        ..Padding::ZERO
    };
    sized_box(inside).padding(space).boxed()
}

#[cfg(test)]
mod tests;
