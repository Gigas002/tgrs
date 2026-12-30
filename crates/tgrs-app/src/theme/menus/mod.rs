//! `[menus]`: what is in the menus.

use super::reader::Reader;

#[cfg(test)]
mod tests;

/// `[menus]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Menus {
    /// How a chat's sound is turned off in its menu.
    pub mute: Mute,
}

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
                "mute" => self.mute = reader.choice(&entry, value, &MUTES).unwrap_or(self.mute),
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
