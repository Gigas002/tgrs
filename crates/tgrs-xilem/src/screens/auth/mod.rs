//! Authentication screen (phone, QR code, verification code, 2FA password, registration).

use tgrs_xilem_ui::{
    atoms::{
        button::chip_button,
        label::{heading_label, muted_label},
    },
    icons::qr_code_card,
    tokens::Theme,
};
use xilem::{
    WidgetView,
    masonry::{
        layout::{Dim, Length},
        properties::types::{CrossAxisAlignment, MainAxisAlignment},
    },
    style::Style,
    view::{flex_col, flex_row, label, sized_box, text_input},
};

use crate::state::{AppState, AuthAnswer, AuthPrompt, GuiCommand};

pub fn auth_screen(state: &AppState, theme: Theme) -> impl WidgetView<AppState> + use<> {
    let (title, hint, show_qr_button, show_secondary, qr_block) = match &state.auth {
        AuthPrompt::Connecting => (
            "Connecting to Telegram…",
            "Initializing TDLib session",
            false,
            false,
            None,
        ),
        AuthPrompt::Login => (
            "Sign in to Telegram",
            "Enter your phone number with country code (e.g. +15551234567), or use QR login.",
            true,
            false,
            None,
        ),
        AuthPrompt::QrCode { link, .. } => (
            "Scan QR Code",
            "Open Telegram on your phone → Settings → Devices → Link Desktop Device.",
            false,
            false,
            Some((state.qr_tree.clone(), link.clone())),
        ),
        AuthPrompt::Code => (
            "Verification Code",
            "Enter the login code sent by Telegram.",
            false,
            false,
            None,
        ),
        AuthPrompt::EmailAddress => (
            "Email Address",
            "Telegram requires an email address to continue.",
            false,
            false,
            None,
        ),
        AuthPrompt::EmailCode => (
            "Email Code",
            "Enter the verification code sent to your email.",
            false,
            false,
            None,
        ),
        AuthPrompt::Password => (
            "Two-Step Verification",
            "Enter your Telegram cloud password.",
            false,
            false,
            None,
        ),
        AuthPrompt::Registration => (
            "Create Account",
            "Enter your first name (and optional last name).",
            false,
            true,
            None,
        ),
        AuthPrompt::Ready => ("Ready", "", false, false, None),
    };

    let is_connecting = state.auth == AuthPrompt::Connecting;
    let is_qr = matches!(state.auth, AuthPrompt::QrCode { .. });
    let auth_kind = state.auth.clone();

    let submit_input = move |s: &mut AppState| {
        let answer = match auth_kind {
            AuthPrompt::Login => AuthAnswer::Phone(s.auth_input.trim().to_owned()),
            AuthPrompt::Registration => AuthAnswer::Registration(
                s.auth_input.trim().to_owned(),
                s.auth_input_secondary.trim().to_owned(),
            ),
            _ => AuthAnswer::Text(s.auth_input.trim().to_owned()),
        };
        s.send(GuiCommand::Auth(answer));
    };

    let submit_clone = submit_input.clone();

    let card = flex_col((
        heading_label(title.to_owned(), theme),
        muted_label(hint.to_owned(), theme),
        state.auth_error.as_ref().map(|err| {
            label(err.clone())
                .text_size(theme.typography.small)
                .color(theme.palette.danger)
        }),
        qr_block.map(|(qr_tree, link)| {
            flex_col((
                qr_tree.map(|tree| {
                    flex_row((qr_code_card(tree, 240.0),))
                        .main_axis_alignment(MainAxisAlignment::Center)
                        .width(Dim::Stretch)
                }),
                muted_label(link, theme),
            ))
            .cross_axis_alignment(CrossAxisAlignment::Center)
            .gap(Length::px(theme.spacing.sm))
            .width(Dim::Stretch)
        }),
        (!is_connecting && !is_qr).then(|| {
            text_input(state.auth_input.clone(), |s: &mut AppState, val| {
                s.auth_input = val;
            })
            .placeholder("Type here…")
            .on_enter(move |s: &mut AppState, _| submit_clone(s))
        }),
        show_secondary.then(|| {
            text_input(
                state.auth_input_secondary.clone(),
                |s: &mut AppState, val| {
                    s.auth_input_secondary = val;
                },
            )
            .placeholder("Last name (optional)")
        }),
        (!is_connecting && !is_qr).then(|| {
            flex_row((
                chip_button("Continue".to_owned(), true, theme, submit_input),
                show_qr_button.then(|| {
                    chip_button(
                        "Login with QR Code".to_owned(),
                        false,
                        theme,
                        |s: &mut AppState| {
                            s.send(GuiCommand::Auth(AuthAnswer::QrCode));
                        },
                    )
                }),
            ))
            .gap(Length::px(theme.spacing.sm))
        }),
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
