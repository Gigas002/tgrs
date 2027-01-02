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
    /// Floating notices.
    pub notices: Notices,
    /// What is only there at times in a chat.
    pub chat: Chat,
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

/// How floating notices come and go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Notices {
    /// At once.
    #[default]
    Pop,
    /// They fade in, and out more slowly, as in Telegram Desktop.
    Fade,
}

const NOTICES: [(&str, Notices); 2] = [("pop", Notices::Pop), ("fade", Notices::Fade)];

/// How the bar for selected messages, the marks beside them and the buttons over the corner of a
/// chat come and go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Chat {
    /// As everything else in the window does.
    #[default]
    Plain,
    /// They slide to their places, as in Telegram Desktop.
    Slide,
}

const CHATS: [(&str, Chat); 2] = [("plain", Chat::Plain), ("slide", Chat::Slide)];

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
                "notices" => {
                    let notices = reader.choice(&entry, value, &NOTICES);
                    self.notices = notices.unwrap_or(self.notices);
                }
                "chat" => {
                    self.chat = reader.choice(&entry, value, &CHATS).unwrap_or(self.chat);
                }
                _ => reader.skip(&entry, "is unknown"),
            }
        }
    }
}
