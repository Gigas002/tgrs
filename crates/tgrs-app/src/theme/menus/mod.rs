//! `[menus]`: what is in the menus.

use super::reader::Reader;

#[cfg(test)]
mod tests;

/// `[menus]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Menus {
    /// The main menu.
    pub main: Main,
    /// How a chat's sound is turned off in its menu.
    pub mute: Mute,
}

/// The main menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Main {
    /// As Settings are.
    #[default]
    Page,
    /// It comes from the left edge of the window, over what is there, as in Telegram Desktop.
    Drawer,
}

const MAINS: [(&str, Main); 2] = [("page", Main::Page), ("drawer", Main::Drawer)];

/// How a chat's sound is turned off in its menu.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Mute {
    /// One entry until it is turned on again, and another for a while.
    #[default]
    Apart,
    /// One entry that opens a menu with both.
    Together,
}

const MUTES: [(&str, Mute); 2] = [("apart", Mute::Apart), ("together", Mute::Together)];

impl Menus {
    /// Lays `[menus]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[menus] {name}");
            match name.as_str() {
                "main" => self.main = reader.choice(&entry, value, &MAINS).unwrap_or(self.main),
                "mute" => self.mute = reader.choice(&entry, value, &MUTES).unwrap_or(self.mute),
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
