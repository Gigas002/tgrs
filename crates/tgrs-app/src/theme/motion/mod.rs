//! `[motion]`: what moves, and how.

use super::reader::Reader;

#[cfg(test)]
mod tests;

/// `[motion]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Motion {
    /// The ring that turns while something is waited for.
    pub spinner: Spinner,
}

/// The ring that turns while something is waited for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Spinner {
    /// It is always as long.
    #[default]
    Steady,
    /// It grows and shrinks while it turns, as in Telegram Desktop.
    Breathing,
}

const SPINNERS: [(&str, Spinner); 2] = [
    ("steady", Spinner::Steady),
    ("breathing", Spinner::Breathing),
];

impl Motion {
    /// Lays `[motion]` over these.
    pub(super) fn read(&mut self, reader: &mut Reader, fields: &toml::Table) {
        for (name, value) in fields {
            let entry = format!("[motion] {name}");
            match name.as_str() {
                "spinner" => {
                    let spinner = reader.choice(&entry, value, &SPINNERS);
                    self.spinner = spinner.unwrap_or(self.spinner);
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
