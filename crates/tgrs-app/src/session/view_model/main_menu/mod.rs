//! The main menu where it comes from the edge of the window (`[menus] main = "drawer"`).

use tgrs_i18n::t;

use super::drawer::{DrawerRow, ProfileHeaderVm};
use crate::{
    session::{Session, overlay::Overlay},
    theme::menus::Main,
};

#[cfg(test)]
mod tests;

/// Where tgrs is made.
pub const HOMEPAGE: &str = env!("CARGO_PKG_REPOSITORY");

/// The main menu as drawn.
#[derive(Debug, Clone)]
pub struct MainMenuVm {
    /// The user.
    pub me: ProfileHeaderVm,
    /// Its entries.
    pub rows: Vec<DrawerRow>,
    /// Which tgrs this is.
    pub version: String,
}

impl Session {
    /// Whether the main menu is open and comes from the edge of the window.
    pub(super) fn main_menu_slides(&self) -> bool {
        matches!(self.overlay, Overlay::MainMenu) && self.config.menus.main == Main::Drawer
    }

    /// The main menu, if it is open and comes from the edge of the window; elsewhere it is one
    /// of the overlays ([`Self::drawer_vm`]).
    pub fn main_menu_vm(&self) -> Option<MainMenuVm> {
        if !self.main_menu_slides() {
            return None;
        }
        let mut rows = self.drawer_vm()?.rows;
        // Apart from the profile, and the saved messages after the contacts
        #[cfg(feature = "contacts")]
        rows.swap(1, 2);
        rows[1].divided = true;
        Some(MainMenuVm {
            me: self.me_vm(),
            rows,
            version: t!("main-menu-version", version = env!("CARGO_PKG_VERSION")),
        })
    }
}
