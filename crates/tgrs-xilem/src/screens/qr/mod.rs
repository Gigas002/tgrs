//! QR codes, and the mark of the app.

use tgrs_app::qr::Qr;
use tgrs_assets::Icon;
use tgrs_i18n::t;
use tgrs_xilem_ui::atoms::{
    picture,
    qr_code::{Plate, disc, qr_code},
    spinner::spinner_around,
};
use xilem::WidgetView;

use super::Any;
use crate::state::AppState;

/// `qr` on its plate, or a plate that waits for it.
pub(super) fn code(state: &mut AppState, qr: Option<&Qr>) -> Any {
    /// Modules of a code to sign in with, side by side.
    const MODULES: usize = 41;
    /// Width of what is inside the ring where codes have no mark.
    const INSIDE: f64 = 44.0;

    let theme = state.theme;
    let of = state.settings.theme.qr.plate(qr.map_or(MODULES, Qr::width));
    let plate = Plate {
        picture: of.picture.into(),
        padding: of.padding.into(),
        radius: of.radius.into(),
    };
    let own = |size| disc(Icon::Mark.path(), size, theme).boxed();
    let size = of.mark.map(f64::from);
    let mark = size.map(|size| logo(state, size).unwrap_or_else(|| own(size)));
    match qr {
        Some(qr) => qr_code(state.qr_picture(qr), t!("gui-qr-code"), plate, mark).boxed(),
        None => {
            let waits = spinner_around(
                mark,
                size.unwrap_or(INSIDE),
                theme.palette.qr_mark,
                theme.motion,
            );
            let mark = Some(waits.boxed());
            qr_code(None, t!("gui-qr-code-waits"), plate, mark).boxed()
        }
    }
}

/// The theme's picture instead of tgrs's mark, if it has one.
pub(super) fn logo(state: &AppState, size: f64) -> Option<Any> {
    Some(picture::logo(state.logo.clone()?, size))
}
