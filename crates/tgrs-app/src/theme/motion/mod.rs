//! `[motion]`: what moves, and how.

use super::reader::Reader;

#[cfg(test)]
mod tests;

/// `[motion]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Motion {
    /// One page of signing in after the other.
    pub pages: Pages,
    /// The ring that turns while something is waited for.
    pub spinner: Spinner,
}

/// How one page of signing in takes the place of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pages {
    /// At its place: it appears.
    #[default]
    Fade,
    /// From the side, as in Telegram Desktop; the cover of the start page goes up.
    Slide,
}

const PAGES: [(&str, Pages); 2] = [("fade", Pages::Fade), ("slide", Pages::Slide)];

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
                "pages" => {
                    self.pages = reader.choice(&entry, value, &PAGES).unwrap_or(self.pages);
                }
                "spinner" => {
                    let spinner = reader.choice(&entry, value, &SPINNERS);
                    self.spinner = spinner.unwrap_or(self.spinner);
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
